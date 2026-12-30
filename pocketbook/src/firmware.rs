//! Whether this program runs on the firmware of the PocketBook.

use engine::firmware;

/// The major version of the firmware that this build is for: 7 on the Q, the
/// hard-float build, and 6 on the Era Lite.
pub const BUILT_FOR: u32 = if cfg!(target_abi = "eabihf") { 7 } else { 6 };

/// Fails with the reason, for the user, if tReader for the major version
/// `built_for` has to stand aside. `text` is what InkView's
/// `GetSoftwareVersion` says, such as `U710.6.10.3462`: a name of the model, a
/// point and the version. None if InkView has no such function.
pub fn check(text: Option<&str>, built_for: u32) -> Result<(), String> {
    let version = match text {
        None => Err("InkView does not say it".into()),
        Some(text) => text
            .trim()
            .split_once('.')
            .map(|(_, version)| version)
            .filter(|version| firmware::major(version).is_some())
            .map(str::to_owned)
            .ok_or_else(|| format!("InkView says \u{201c}{}\u{201d}", text.trim())),
    };
    firmware::check(version, built_for)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_major_version_runs_whatever_the_model_and_the_rest() {
        for (text, built_for) in [
            ("U710.6.10.3462", 6),
            ("U710.6.11.2124", 6),
            ("U743g.6.8.4143", 6),
            ("U5084.7.0.284", 7),
            ("U5084.7.1.1\n", 7),
        ] {
            assert_eq!(check(Some(text), built_for), Ok(()), "{text}");
        }
    }

    #[test]
    fn another_major_version_stands_aside_with_a_reason() {
        for (text, built_for, found) in [
            ("U710.5.20.1452", 6, "5.20.1452"),
            ("U710.7.0.284", 6, "7.0.284"),
            ("U5084.6.12.100", 7, "6.12.100"),
            ("U5084.8.0.1", 7, "8.0.1"),
        ] {
            let why =
                format!("this tReader is for firmware {built_for}, and this device has {found}");
            assert_eq!(check(Some(text), built_for), Err(why), "{text}");
        }
    }

    #[test]
    fn a_text_without_a_version_stands_aside_and_is_in_the_reason() {
        // A version without a model is one of them: InkView always writes one.
        for text in ["", "U710", "U710.6", "6.10.3462", "U710.6.x.1", "U710 6 10"] {
            let why = format!(
                "this tReader is for firmware 6, and the version of this device cannot be read: \
                 InkView says \u{201c}{text}\u{201d}"
            );
            assert_eq!(check(Some(text), 6), Err(why), "{text:?}");
        }
    }

    #[test]
    fn an_inkview_without_the_function_stands_aside() {
        let why = "this tReader is for firmware 6, and the version of this device cannot be read: \
                   InkView does not say it";
        assert_eq!(check(None, 6), Err(why.into()));
    }
}
