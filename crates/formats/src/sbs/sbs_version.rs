/// A version a person chose for an SBS file to declare, in place of the schema revision and release we normally write
///
/// It changes the header only. The contents keep the structure MaterialCraft writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SbsVersion(String);

impl SbsVersion {
    /// The version to suggest when the file is meant for another application
    pub const SUGGESTED: &str = "1.1.0.202601";

    /// Accept the form of a schema revision: four numbers separated by dots
    pub fn parse(text: &str) -> Option<Self> {
        const PARTS: usize = 4;
        const MAX_PART_DIGITS: usize = 9;

        let text = text.trim();
        let number = |part: &str| (1..=MAX_PART_DIGITS).contains(&part.len()) && part.bytes().all(|c| c.is_ascii_digit());
        (text.split('.').count() == PARTS && text.split('.').all(number)).then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
