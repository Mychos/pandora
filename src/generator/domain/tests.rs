use super::*;

#[test]
fn generator_honours_length_and_classes() {
    let recipe = Recipe {
        len: 32,
        upper: true,
        lower: true,
        digits: true,
        symbols: false,
    };
    let pw = generate(&recipe);
    assert_eq!(pw.chars().count(), 32);
    assert!(pw.chars().all(|c| c.is_ascii_alphanumeric()));
    assert!(pw.chars().any(|c| c.is_ascii_uppercase()));
    assert!(pw.chars().any(|c| c.is_ascii_lowercase()));
    assert!(pw.chars().any(|c| c.is_ascii_digit()));
    let none = Recipe {
        upper: false,
        lower: false,
        digits: false,
        symbols: false,
        ..recipe
    };
    assert!(generate(&none).is_empty());
}
