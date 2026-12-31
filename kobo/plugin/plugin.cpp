// The part of tReader that Nickel loads when it starts. It stays small, because
// a fault here can keep the device from starting. The engine library, which
// does the rest, is loaded at the first book that the user opens.
#include "nickel.h"
#include "treader.h"
#include <NickelHook.h>
#include <QApplication>
#include <QBasicTimer>
#include <QDateTime>
#include <QFile>
#include <QImage>
#include <QPainter>
#include <QTouchEvent>
#include <dlfcn.h>

#define FOLDER "/mnt/onboard/.adds/treader"
// Without this file all books go to Nickel, and the plugin removes itself at
// the next start.
#define SWITCH FOLDER "/enabled"
#define VERSION_FILE "/mnt/onboard/.kobo/version"
#define ENGINE_FOLDER "/usr/local/treader"
#define ENGINE_FILE ENGINE_FOLDER "/libtreader_engine.so"

namespace {
const int prepareDelay = 50; // In ms, so that the panel gets the page first.
// In ms. A slide shows the value of its light when that has not changed for this
// long, because the panel is slow.
const int noticeDelay = 150;
const int noticeTime = 1500; // In ms, after the finger has left.
const int holdTime = 350;    // In ms, a long press, as in Kobo's reader.
const int holdReach = 30;    // In pixels, how far a finger may move in one.

Nickel nickel;

struct Engine
{
    decltype(&treader_runs) runs;
    decltype(&treader_open) open;
    decltype(&treader_page) page;
    decltype(&treader_touch) touch;
    decltype(&treader_define) define;
    decltype(&treader_light) light;
    decltype(&treader_level) level;
    decltype(&treader_shown) shown;
    decltype(&treader_notice) notice;
    decltype(&treader_prepare) prepare;
    decltype(&treader_save) save;
    decltype(&treader_percent) percent;
    decltype(&treader_close) close;
} engine;

template<typename Function>
bool find(void *library, const char *name, Function &function)
{
    function = reinterpret_cast<Function>(dlsym(library, name));
    return function;
}

// Adds a line without a time to the file where the user finds the reasons of
// failures. The Rust part cuts it back to its last lines.
void writeError(const char *error)
{
    QFile log(FOLDER "/last-error.log");
    if (log.open(QIODevice::WriteOnly | QIODevice::Append)) {
        log.write(error);
        log.write("\n");
    }
}

// The library is never unloaded.
bool loadEngine()
{
    static bool loaded = false;
    if (loaded)
        return true;
    void *library = dlopen(ENGINE_FILE, RTLD_NOW | RTLD_LOCAL);
    loaded = library && find(library, "treader_runs", engine.runs)
            && find(library, "treader_open", engine.open)
            && find(library, "treader_page", engine.page)
            && find(library, "treader_touch", engine.touch)
            && find(library, "treader_define", engine.define)
            && find(library, "treader_light", engine.light)
            && find(library, "treader_level", engine.level)
            && find(library, "treader_shown", engine.shown)
            && find(library, "treader_notice", engine.notice)
            && find(library, "treader_prepare", engine.prepare)
            && find(library, "treader_save", engine.save)
            && find(library, "treader_percent", engine.percent)
            && find(library, "treader_close", engine.close);
    if (!loaded)
        writeError(dlerror());
    return loaded;
}

// Whether tReader is for this firmware. If not, nothing of Nickel's may be
// called but its own reader.
bool runsHere()
{
    return loadEngine() && engine.runs(VERSION_FILE, FOLDER);
}

const int unknown = -1;

// Tells Kobo's library that the user reads the book now, and how far. Only the
// last page has 100 percent, and there the book is finished. If the percent is
// unknown, the library keeps the one it has. Kobo's bookmark is not touched.
void updateLibrary(const QString &id, int percent)
{
    if (!nickel.device || !nickel.databaseName || !nickel.updateBook) {
        writeError("This firmware lacks a function to tell Kobo's library the progress.");
        return;
    }
    QVariantMap columns;
    columns["ReadStatus"] = percent == 100 ? 2 : 1;
    columns["FirstTimeReading"] = false; // Or the library still says "Unread".
    columns["HideFromHomePage"] = false;
    columns["DateLastRead"] = QDateTime::currentDateTimeUtc().toString(Qt::ISODate);
    if (percent != unknown)
        columns["___PercentRead"] = percent;
    QVariantMap match;
    match["ContentID"] = id;
    if (!nickel.updateBook(id, columns, match, nickel.databaseName(nickel.device())))
        writeError("Kobo's library did not take the progress. Its database may have been busy.");
}

bool canChangeLight()
{
    return nickel.brightness && nickel.setBrightness && nickel.warmth && nickel.setWarmth
            && nickel.device && nickel.newSettings && nickel.powerSettings
            && nickel.keepBrightness && nickel.keepWarmth && nickel.keepAutoWarmth
            && nickel.cancelBrightness && nickel.cancelWarmth;
}

// Changes the light at once. Nickel may be animating it, as after a wake, and
// would go on to write over the new value.
void setLight(int light, int level)
{
    if (light == TREADER_BRIGHTNESS) {
        nickel.cancelBrightness(nullptr);
        nickel.setBrightness(nullptr, level, 0);
    } else {
        nickel.cancelWarmth(nullptr);
        nickel.setWarmth(nullptr, level, true, 0);
    }
}

// Nickel sets the kept light at each wake and start, and its slider shows it.
void keepLight(int light, int level)
{
    setLight(light, level); // An animation may have run since the last set.
    static void *settings[16]; // More than the object needs. It is never deleted.
    if (!settings[0]) {
        nickel.newSettings(settings, nickel.device(), false);
        settings[0] = nickel.powerSettings + 2; // The functions start there.
    }
    if (light == TREADER_BRIGHTNESS) {
        nickel.keepBrightness(settings, level);
        return;
    }
    // First, or Nickel sets the warmth by the time of day again. Its own slider
    // does the same.
    nickel.keepAutoWarmth(settings, false);
    nickel.keepWarmth(settings, level);
}

class Page : public QWidget
{
public:
    Page(treader_book *book, const QString &id) : book(book), id(id)
    {
        setAttribute(Qt::WA_AcceptTouchEvents);
        setAttribute(Qt::WA_OpaquePaintEvent);
        // Nickel hides its status bar when all of these are false.
        for (const char *name : { "showTitle", "showIndicators", "showStatusBottomLine" })
            setProperty(name, false);
    }

    AbstractController *controller = nullptr;

    // Fetches the current page of the book.
    bool fetch()
    {
        if (!take(engine.page(book)))
            return false;
        isNoticed = false;
        if (!light) // A slide that goes on may still show its value.
            noticeTimer.stop();
        prepareSoon();
        return true;
    }

    void prepareSoon()
    {
        if (book)
            timer.start(prepareDelay, this);
    }

    // Kobo's Qt passes these attributes to the panel with each update. A flash
    // stays due until the paint, so that a second update before the paint does
    // not take it back.
    void flash(bool on)
    {
        isFlashDue = isFlashDue || on;
        setAttribute(Qt::WA_KoboEpdWfModeGC16, isFlashDue);
        setAttribute(Qt::WA_KoboEpdUpdateModeFull, isFlashDue);
        setAttribute(Qt::WA_KoboEpdWfModeGLR32, !isFlashDue); // GLR16 on this panel.
        setAttribute(Qt::WA_KoboEpdUpdateModePartial, !isFlashDue);
    }

    // No work until the page appears again, because Nickel may now end.
    void save()
    {
        holdTimer.stop();
        hideNotice(); // Or it would still be there after a wake.
        noticeTimer.stop();
        timer.stop(); // After the above, which starts it.
        // Qt may never tell that the finger of a slide left a page that is gone.
        if (light && level != kept) {
            keepLight(light, level);
            kept = level; // So that its release, if it comes, keeps nothing twice.
        }
        if (!book)
            return;
        engine.save(book);
        const int percent = engine.percent(book);
        if (percent != unknown) // Or the engine panicked, and the log has the reason.
            updateLibrary(id, percent);
    }

    // Nickel deletes the page later, and events can still come until then.
    void leave()
    {
        holdTimer.stop();
        noticeTimer.stop();
        timer.stop();
        if (book)
            engine.close(book);
        book = nullptr;
    }

protected:
    void paintEvent(QPaintEvent *) override
    {
        QPainter painter(this);
        painter.drawImage(0, 0, image);
        isFlashDue = false; // The attributes stay for the update of this paint.
    }

    void timerEvent(QTimerEvent *event) override
    {
        if (event->timerId() == holdTimer.timerId()) {
            holdTimer.stop();
            lookUp();
            return;
        }
        if (event->timerId() == noticeTimer.timerId()) {
            noticeTimer.stop();
            if (light)
                showNotice();
            else
                hideNotice();
            return;
        }
        timer.stop(); // It runs only while there is work.
        // Once, when the first page is on the panel, because the database can
        // be slow. Like Nickel's reader, this makes a finished book one that is
        // being read, until it is saved on its last page.
        if (isNew)
            updateLibrary(id, unknown);
        isNew = false;
        if (engine.prepare(book))
            timer.start(0, this); // Touches come first.
    }

    bool event(QEvent *event) override
    {
        switch (event->type()) {
        case QEvent::TouchBegin: {
            const auto &finger = static_cast<QTouchEvent *>(event)->touchPoints().first();
            light = TREADER_NO_LIGHT;
            pressing = finger.id();
            pressed = finger.pos().toPoint();
            held = noFinger;
            if (book)
                holdTimer.start(holdTime, this);
            return true;
        }
        case QEvent::TouchUpdate:
        case QEvent::TouchEnd: {
            const auto &fingers = static_cast<QTouchEvent *>(event)->touchPoints();
            const QPointF by = fingers.first().pos() - fingers.first().startPos();
            if (fingers.size() > 1 || by.x() * by.x() + by.y() * by.y() > holdReach * holdReach)
                holdTimer.stop();
            // Each finger counts by itself, also while another one changes a
            // light, so a resting thumb does not block the other hand.
            for (const auto &finger : fingers) {
                // The finger of a long press has done its work.
                if (finger.id() == held || slid(finger)
                    || finger.state() != Qt::TouchPointReleased)
                    continue;
                holdTimer.stop();
                touched(finger.startPos().toPoint(), finger.pos().toPoint());
            }
            return true;
        }
        case QEvent::TouchCancel:
            holdTimer.stop();
            return true;
        default:
            return QWidget::event(event);
        }
    }

private:
    treader_book *book; // Null after Nickel has closed the page.
    const QString id;   // The name of the book in Kobo's database.
    bool isNew = true;
    QImage image;
    bool isNoticed = false; // Whether the image has the notice of a light.
    bool isFlashDue = false; // Whether a flash was asked for and not painted.
    QBasicTimer timer;
    QBasicTimer noticeTimer; // Its own, as the other one restarts for the work.
    // The finger that changes a light: where its slide and the light began, what
    // the light is now, and what Nickel has stored.
    int light = TREADER_NO_LIGHT, slider, began, start, level, kept;
    // A long press: the first finger of a touch and where it came down, and the
    // finger whose long press showed a definition.
    static const int noFinger = -1;
    QBasicTimer holdTimer;
    int pressing, held = noFinger;
    QPoint pressed;

    // Shows the definition of the word under a finger that rests, if there is
    // one.
    void lookUp()
    {
        if (!book)
            return;
        const int answer = engine.define(book, pressed.x(), pressed.y());
        if (answer == TREADER_NOTHING)
            return; // The release is a tap, as ever.
        held = pressing;
        obey(answer);
    }

    // Makes the pixels of the engine the image of the page. False if there are
    // none, after a failure.
    bool take(const uint8_t *pixels)
    {
        if (!pixels)
            return false;
        image = QImage(pixels, TREADER_WIDTH, TREADER_HEIGHT, TREADER_WIDTH,
                       QImage::Format_Indexed8);
        QVector<QRgb> grays(256);
        for (int gray = 0; gray < 256; ++gray)
            grays[gray] = qRgb(gray, gray, gray);
        image.setColorTable(grays); // This also copies the pixels.
        return true;
    }

    // Shows the value of the light that the finger changes over the page.
    void showNotice()
    {
        if (!book || !take(engine.notice(book, light, level)))
            return;
        isNoticed = true;
        flash(false);
        update();
    }

    void hideNotice()
    {
        if (isNoticed && book && fetch()) {
            flash(false);
            update();
        }
    }

    // Returns true only for the finger that changes a light. There is never
    // more than one such finger.
    bool slid(const QTouchEvent::TouchPoint &finger)
    {
        const QPoint from = finger.startPos().toPoint(), to = finger.pos().toPoint();
        const bool released = finger.state() == Qt::TouchPointReleased;
        if (!light) {
            if (released || !book || !canChangeLight())
                return false;
            light = engine.light(book, from.x(), from.y(), to.x(), to.y());
            if (!light)
                return false;
            slider = finger.id();
            began = to.y();
            start = light == TREADER_BRIGHTNESS ? nickel.brightness(nullptr)
                                                : nickel.warmth(nullptr);
            level = kept = start;
        }
        if (finger.id() != slider)
            return false;
        const int wanted = engine.level(light, start, began - to.y());
        if (wanted != level && book) { // Not after the book is closed.
            // Not at each step, as many of warmth show the same percent.
            if (engine.shown(light, wanted) != engine.shown(light, level))
                noticeTimer.start(noticeDelay, this);
            level = wanted;
            setLight(light, level);
        }
        if (released) {
            if (level != kept)
                keepLight(light, level);
            if (book) { // No timer after the book is closed.
                showNotice();
                noticeTimer.start(noticeTime, this);
            }
            light = TREADER_NO_LIGHT;
        }
        return true;
    }

    void touched(QPoint from, QPoint to)
    {
        if (!book)
            return;
        const int answer = engine.touch(book, from.x(), from.y(), to.x(), to.y());
        if (answer != TREADER_NOTHING)
            obey(answer);
    }

    // Shows what the engine has done. The answer is not TREADER_NOTHING.
    void obey(int answer)
    {
        if (answer == TREADER_CLOSE || !fetch()) {
            nickel.pop(nickel.mainWindow(), controller);
            return;
        }
        flash(answer == TREADER_FLASH);
        update();
    }
};

// Nickel owns the page and, through it, the controller after the push.
class PageController final : public QObject, public AbstractController
{
public:
    explicit PageController(Page *page) : page(page) { page->controller = this; }

    // At the start and after sleep.
    void viewWillAppear() override
    {
        page->flash(true);
        page->prepareSoon();
    }
    // At sleep, and before each viewWillBeDestroyed of an open page.
    void viewWillDisappear() override { page->save(); }
    // At close, and at USB before the storage goes away.
    void viewWillBeDestroyed() override { page->leave(); }
    void loadView() override { view = page; }

private:
    Page *const page;
};

// All EPUB files on the device, but Kobo's own format, KEPUB, and the books
// that the user keeps in Kobo's reader by their name.
bool isForTreader(const QString &id)
{
    const auto ends = [&id](const char *end) { return id.endsWith(end, Qt::CaseInsensitive); };
    return id.startsWith("file:///") && ends(".epub") && !ends(".kepub.epub")
            && !ends(".kobo.epub");
}

// Returns false if Nickel has to open the book.
bool openBook(const QString &id)
{
    if (!isForTreader(id))
        return false;
    treader_book *book = engine.open(id.mid(7).toUtf8().constData(), FOLDER);
    if (!book)
        return false;
    Page *page = new Page(book, id);
    if (!page->fetch()) {
        page->leave();
        delete page;
        return false;
    }
    nickel.push(nickel.mainWindow(), new PageController(page), false);
    // Without an active window, Qt sends touches to a hidden one of Nickel's.
    if (!QApplication::activeWindow())
        page->activateWindow();
    return true;
}

bool removeEngine()
{
    return nh_delete_file(ENGINE_FILE) && nh_delete_dir(ENGINE_FOLDER);
}

// Fails, so that NickelHook takes the hook back and writes its log to the drive,
// if this firmware lacks something that a book needs. On a firmware that tReader
// is not for, that is no failure.
int checkNickel()
{
    const bool complete = nickel.showReader && nickel.mainWindow && nickel.push && nickel.pop
            && nickel.contentId;
    return !complete && runsHere();
}
} // namespace

extern "C" __attribute__((visibility("default"))) void
treader_show_reader(void *mixin, const void *volume, const void *keys, void *library,
                    const void *bookmark)
{
    if (!QFile::exists(SWITCH) || !runsHere() || !openBook(nickel.contentId(volume)))
        nickel.showReader(mixin, volume, keys, library, bookmark);
}

static nh_info info = {
    .name = "tReader",
    .desc = "Opens EPUB books in tReader",
    .uninstall_flag = nullptr,
    .uninstall_xflag = SWITCH,
    .failsafe_delay = 3,
};

// All are optional for NickelHook, and checkNickel looks for those that a book
// needs.
static nh_hook hooks[] = {
    { .sym = "_ZN24AbstractReadingViewMixin10showReaderERK6VolumeRK7QVectorI10ContentKeyE"
             "P25AbstractLibraryControllerIS0_ERK8Bookmark",
      .sym_new = "treader_show_reader",
      .lib = "libnickel.so.1.0.0",
      .out = nh_symoutptr(nickel.showReader),
      .desc = nullptr,
      .optional = true },
    {},
};

static nh_dlsym symbols[] = {
    { "_ZN20MainWindowController14sharedInstanceEv", nh_symoutptr(nickel.mainWindow), nullptr, true },
    { "_ZN20MainWindowController4pushEP18AbstractControllerb", nh_symoutptr(nickel.push), nullptr, true },
    { "_ZN20MainWindowController3popEP18AbstractController", nh_symoutptr(nickel.pop), nullptr, true },
    { "_ZNK7Content5getIdEv", nh_symoutptr(nickel.contentId), nullptr, true },
    // Without these, books open all the same.
    { "_ZN6Device16getCurrentDeviceEv", nh_symoutptr(nickel.device), nullptr, true },
    { "_ZNK6Device9getDbNameEv", nh_symoutptr(nickel.databaseName), nullptr, true },
    { "_ZN13VolumeManager12updateFieldsERK7QStringRK4QMapIS0_8QVariantES7_S2_",
      nh_symoutptr(nickel.updateBook), nullptr, true },
    { "_ZNK10FrontLight10brightnessEv", nh_symoutptr(nickel.brightness), nullptr, true },
    { "_ZNK10FrontLight13setBrightnessEii", nh_symoutptr(nickel.setBrightness), nullptr, true },
    { "_ZN10FrontLight24cancelBrightnessChangingEv", nh_symoutptr(nickel.cancelBrightness),
      nullptr, true },
    { "_ZN10FrontLight25cancelTemperatureChangingEv", nh_symoutptr(nickel.cancelWarmth), nullptr,
      true },
    { "_ZNK10FrontLight11temperatureEv", nh_symoutptr(nickel.warmth), nullptr, true },
    { "_ZN10FrontLight14setTemperatureEibi", nh_symoutptr(nickel.setWarmth), nullptr, true },
    { "_ZN8SettingsC2ERK6Deviceb", nh_symoutptr(nickel.newSettings), nullptr, true },
    { "_ZTV13PowerSettings", nh_symoutptr(nickel.powerSettings), nullptr, true },
    { "_ZN13PowerSettings18setFrontLightLevelEi", nh_symoutptr(nickel.keepBrightness), nullptr, true },
    { "_ZN13PowerSettings15setColorSettingEi", nh_symoutptr(nickel.keepWarmth), nullptr, true },
    { "_ZN13PowerSettings19setAutoColorEnabledEb", nh_symoutptr(nickel.keepAutoWarmth), nullptr, true },
    {},
};

NickelHook(.init = checkNickel, .info = &info, .hook = hooks, .dlsym = symbols,
           .uninstall = removeEngine)
