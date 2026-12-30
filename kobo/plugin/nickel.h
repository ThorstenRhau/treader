// The parts of Nickel that the plugin uses, from firmware 4.46.23852. The class
// is adapted from Kobalt (MIT), see THIRD_PARTY_NOTICES.md.
#pragma once
#include <QPointer>
#include <QSize>
#include <QString>
#include <QVariantMap>
#include <QWidget>

// Nickel shows every screen as the view of a controller. The functions are in
// the order of Nickel's table, and inline, so that the plugin needs no symbol
// for the class.
class AbstractController
{
public:
    virtual ~AbstractController() {}
    virtual QSize size() { return QSize(-1, -1); }
    virtual void viewWillAppear() {}
    virtual void viewWillDisappear() {}
    virtual void viewWillBeDestroyed() {}
    virtual int allowedOrientations() const { return 5; }
    virtual int navSection() const { return 0; } // 0 hides the footer.
    virtual void loadView() = 0;                 // Must set view.

protected:
    QPointer<QWidget> view;
};

static_assert(sizeof(AbstractController) == 12, "Nickel's class has 12 bytes");

// NickelHook looks these up when the plugin loads.
struct Nickel
{
    void (*showReader)(void *mixin, const void *volume, const void *keys, void *library,
                       const void *bookmark);
    void *(*mainWindow)();
    void (*push)(void *mainWindow, AbstractController *, bool);
    void (*pop)(void *mainWindow, AbstractController *);
    QString (*contentId)(const void *volume);
    // For the reading progress. Null if the firmware has no such function.
    const void *(*device)();
    const QString &(*databaseName)(const void *device);
    // Changes columns of the books that match, in the database and then in
    // Nickel's cache. Returns false if the database did not take it.
    bool (*updateBook)(const QString &id, const QVariantMap &columns, const QVariantMap &match,
                       const QString &database);
    // For the light. Null if the firmware has no such function. The six of
    // FrontLight do not use their object, so they get none. Brightness is 0 to
    // 100, warmth 1500 to 6400 K, and a time of 0 ms changes it at once, but
    // does not stop an animation of Nickel's.
    int (*brightness)(const void *none);
    void (*setBrightness)(const void *none, int percent, int ms);
    void (*cancelBrightness)(void *none);
    int (*warmth)(const void *none);
    void (*setWarmth)(void *none, int kelvin, bool, int ms);
    void (*cancelWarmth)(void *none);
    // PowerSettings, a class with 28 bytes, is Settings with another table.
    void (*newSettings)(void *settings, const void *device, bool);
    void **powerSettings;
    void (*keepBrightness)(void *settings, int percent);
    void (*keepWarmth)(void *settings, int kelvin);
    void (*keepAutoWarmth)(void *settings, bool);
};
