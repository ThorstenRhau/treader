//! Whether tReader runs on the firmware of a device. It does only on the major
//! version that it was built and tried for, because another one may have changed
//! what tReader calls. How a device says its version is in `kobo` and
//! `pocketbook`.

/// The first number of a version such as `4.46.23852`. None if the text is not
/// three numbers with points between them.
pub fn major(version: &str) -> Option<u32> {
    let number = |part: &str| {
        let is_number = part.bytes().all(|byte| byte.is_ascii_digit());
        is_number.then(|| part.parse().ok()).flatten()
    };
    let numbers: Option<Vec<u32>> = version.split('.').map(number).collect();
    match numbers?[..] {
        [major, _, _] => Some(major),
        _ => None,
    }
}

/// Fails with the reason, for the user, if tReader for the major version
/// `built_for` has to stand aside. `version` is that of the device, for which
/// [`major`] has a number, or why it cannot be read.
pub fn check(version: Result<String, String>, built_for: u32) -> Result<(), String> {
    let found = match version {
        Ok(version) if major(&version) == Some(built_for) => return Ok(()),
        Ok(version) => format!("this device has {version}"),
        Err(why) => format!("the version of this device cannot be read: {why}"),
    };
    Err(format!(
        "this tReader is for firmware {built_for}, and {found}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_three_numbers_and_the_first_is_the_major_one() {
        for (version, expected) in [
            ("4.46.23852", 4),
            ("5.2.190625", 5),
            ("6.0.279225", 6),
            ("7.0.284", 7),
            ("10.1.2", 10),
        ] {
            assert_eq!(major(version), Some(expected), "{version}");
        }
        for text in [
            "",
            "4",
            "4.46",
            "4.46.",
            ".46.23852",
            "4.46.23852.1",
            "v4.46.23852",
            "+4.46.23852",
            "4.46.23852 ",
            "4,46,23852",
            "99999999999.1.1",
            "none",
        ] {
            assert_eq!(major(text), None, "{text:?}");
        }
    }

    #[test]
    fn another_minor_version_or_build_still_runs() {
        for version in ["4.46.23852", "4.0.1", "4.99.99999"] {
            assert_eq!(check(Ok(version.into()), 4), Ok(()), "{version}");
        }
    }

    #[test]
    fn another_major_version_gives_a_reason_with_both() {
        for version in ["5.2.190625", "6.0.279225", "3.19.5761", "44.46.23852"] {
            let why = format!("this tReader is for firmware 4, and this device has {version}");
            assert_eq!(check(Ok(version.into()), 4), Err(why));
        }
    }

    #[test]
    fn a_version_that_cannot_be_read_gives_a_reason() {
        let why = "this tReader is for firmware 4, and the version of this device cannot be \
                   read: no file";
        assert_eq!(check(Err("no file".into()), 4), Err(why.into()));
    }
}
