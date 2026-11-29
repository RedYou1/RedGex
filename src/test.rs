use std::rc::Rc;

use crate::*;

#[test]
fn or_in_root1() {
    assert_eq!(
        None,
        parse::next_or_in_root("(awed|dwaevsr)[awdef|adefsrvr]a")
    );
    assert_eq!(
        None,
        parse::next_or_in_root("(awed|dwaevsr)[awdef|adefsrvr]\\|a")
    );
    let t = "(awed|dwaevsr)[awdef|adefsrvr]|a";
    assert_eq!(Some(30), parse::next_or_in_root(t));
    assert_eq!(None, parse::next_or_in_root(&t[31..]));
    let t = "(awed|dwaevsr)|[awdef|adefsrvr]|a";
    assert_eq!(Some(14), parse::next_or_in_root(t));
    assert_eq!(Some(16), parse::next_or_in_root(&t[15..]));
}

#[test]
fn get_end_of_group1() {
    assert_eq!(None, parse::get_end_of_group(""));
    assert_eq!(None, parse::get_end_of_group("("));
    assert_eq!(None, parse::get_end_of_group("(\\)"));
    assert_eq!(Some(1), parse::get_end_of_group("()"));
    assert_eq!(Some(2), parse::get_end_of_group("(a)"));
    assert_eq!(Some(2), parse::get_end_of_group("(|)"));
}

#[test]
fn get_end_of_any1() {
    assert_eq!(None, parse::get_end_of_any(""));
    assert_eq!(None, parse::get_end_of_any("["));
    assert_eq!(Some(1), parse::get_end_of_any("[]"));
    assert_eq!(Some(2), parse::get_end_of_any("[a]"));
    assert_eq!(Some(2), parse::get_end_of_any("[|]"));
}

#[test]
fn expand_any1() {
    assert_eq!(Rc::from(""), parse::expand_any(""));
    assert_eq!(Rc::from("a"), parse::expand_any("a"));
    assert_eq!(Rc::from(parse::PREFAB[0].1), parse::expand_any("\\w"));
    assert_eq!(Rc::from("a|bghijkl"), parse::expand_any("a|bg-l"));
    assert_eq!(Rc::from("0123"), parse::expand_any("0-3"));
    assert_eq!(
        Rc::from("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_-. /="),
        parse::expand_any(r"\w\-. /=")
    );

    assert_eq!(Rc::from(""), parse::expand_any(""));
    assert_eq!(Rc::from("a"), parse::expand_any("a"));
    assert_eq!(Rc::from(parse::PREFAB[0].1), parse::expand_any("\\w"));
    assert_eq!(Rc::from("a|bghijkl"), parse::expand_any("a|bg-l"));
}

#[test]
#[should_panic]
fn expand_any2() {
    assert_eq!(Rc::from(parse::PREFAB[0].1), parse::expand_any("\\W"));
}

#[test]
fn get_end_of_static1() {
    assert_eq!(1, parse::get_end_of_static("l"));
    assert_eq!(5, parse::get_end_of_static("lawdf"));
    assert_eq!(5, parse::get_end_of_static("lawdf(defsvrfb)"));
    assert_eq!(5, parse::get_end_of_static("lawdf?"));
    assert_eq!(5, parse::get_end_of_static("lawdf+"));
    assert_eq!(5, parse::get_end_of_static("lawdf[ae]"));
}

#[test]
fn matchs1() {
    assert_eq!(
        vec![
            vec!["ABC"],
            vec!["AB"],
            vec!["A"],
            vec!["BC"],
            vec!["B"],
            vec!["C"],
        ],
        RedGex::new("[a-zA-Z]+").all_matchs_vec("ABC")
    );
    assert_eq!(
        vec![
            vec!["ABC"],
            vec!["AB"],
            vec!["A"],
            vec![""],
            vec!["BC"],
            vec!["B"],
            vec!["C"],
        ],
        RedGex::new("[a-zA-Z]*").all_matchs_vec("ABC")
    );
    assert_eq!(
        vec![vec!["ABC"], vec!["AB"], vec!["A"], vec![""],],
        RedGex::new("^[a-zA-Z]*").all_matchs_vec("ABC")
    );
    assert_eq!(
        vec![vec!["ABC"], vec!["BC"], vec!["C"], vec![""]],
        RedGex::new("[a-zA-Z]*$").all_matchs_vec("ABC")
    );
    assert_eq!(
        vec![vec!["ABC"]],
        RedGex::new("^[a-zA-Z]*$").all_matchs_vec("ABC")
    );
}

#[test]
fn matchs2() {
    assert_eq!(
        vec![vec!["abbabacabbaba", "abbaba", "a"]],
        RedGex::new("^((a|b)*)c\\1$").all_matchs_vec("abbabacabbaba")
    );
}

#[test]
fn dot_matching_respects_dot_all() {
    assert!(!RedGex::new("^.$").matches_at("\n", 0));
    assert!(RedGex::new_with_flags("^.$", "s").matches_at("\n", 0));
    assert!(!RedGex::new("^[^]$").matches_at("\n", 0));
    assert!(RedGex::new_with_flags("^[^]$", "s").matches_at("\n", 0));
}

#[test]
fn non_capturing_groups_preserve_capture_indexes() {
    assert_eq!(
        Some(vec!["bcc", "c"]),
        RedGex::new("^(?:a|b)(c)\\1$").first_match("bcc")
    );
}

#[test]
fn accepts_web_dsn_regular_expression() {
    let regex = RedGex::new(
        r"^(?:(\w+):)\/\/(?:(\w+)(?::(\w+)?)?@)((?:\[[:.%\w]+\]|[\w.-]+))(?::(\d+))?\/(.+)",
    );

    assert_eq!(
        Some(vec![
            "https://public:secret@example.org:443/42",
            "https",
            "public",
            "secret",
            "example.org",
            "443",
            "42",
        ]),
        regex.first_match("https://public:secret@example.org:443/42")
    );
}

#[test]
fn accepts_web_vpn_path_regular_expression() {
    let regex = RedGex::new(r"^.+\/vpn\/download\/(mac|windows|linux)(?:\/[^]*)?\/?");

    assert_eq!(
        Some(vec!["https://example.test/vpn/download/windows", "windows",]),
        regex.first_match("https://example.test/vpn/download/windows")
    );
}

#[test]
fn accepts_web_locale_regular_expression() {
    let regex = RedGex::new(r"^(\/\w{2}-\w{2}\/|\/\w{2,3}\/)");

    assert_eq!(
        Some(vec!["/en-US/", "/en-US/"]),
        regex.first_match("/en-US/home")
    );
}

#[test]
fn accepts_web_sentry_stack_regular_expression() {
    let regex = RedGex::new_with_flags(
        r"^\s*(.*?)(?:\((.*?)\))?(?:^|@)?((?:[-a-z]+)?:\/.*?|\[native code\]|[^@]*(?:bundle|\d+\.js)|\/[\w\-. /=]+)(?::(\d+))?(?::(\d+))?\s*$",
        "i",
    );

    assert!(
        regex
            .first_match("TypeError: bad @https://example.test/app.js:12:34")
            .is_some()
    );
}

#[test]
fn javascript_web_regex_primitives_match() {
    assert_eq!(Some(vec!["-"]), RedGex::new("[-.+*]").first_match("-"));
    assert_eq!(
        Some(vec!["Windows"]),
        RedGex::new(r"Windows(?=;)").first_match("Windows;")
    );
    assert_eq!(
        Some(vec![";moz-banner-pencil="]),
        RedGex::new(r"(?:^|;\s*)moz-banner-pencil\s*\=").first_match(";moz-banner-pencil=")
    );
    assert_eq!(
        Some(vec!["Mozilla", "Mozilla"]),
        RedGex::new(r"^\??(.*)").first_match("Mozilla")
    );
    assert_eq!(Some(vec!["", ""]), RedGex::new(r"^\??(.*)").first_match(""));
    assert_eq!(
        Some(vec!["ab@", "a"]),
        RedGex::new(r"^(a)(?:b)@$").first_match("ab@")
    );
    assert_eq!(
        Some(vec!["a@", "a"]),
        RedGex::new(r"^(a)(?:b)?@$").first_match("a@")
    );
    assert_eq!(
        Some(vec!["ab", "a"]),
        RedGex::new(r"^(a)?b$").first_match("ab")
    );
    assert_eq!(
        Some(vec!["a:b@", "a"]),
        RedGex::new(r"^(a)(?::\w+)?@$").first_match("a:b@")
    );
    assert_eq!(
        Some(vec!["public:secret@", "public", "secret"]),
        RedGex::new(r"^(\w+)(?::(\w+)?)?@$").first_match("public:secret@")
    );
}

#[test]
fn matchs3() {
    let redgex = RedGex::new("^([\\w;]{,5})\\D\\s(\\$|3|8|\\1)$");

    assert_eq!(
        vec![vec!["a7;r,\t$", "a7;r", "$"]],
        redgex.all_matchs_vec("a7;r,\t$")
    );

    assert_eq!(
        vec![vec!["a7;r,\ta7;r", "a7;r", "a7;r"]],
        redgex.all_matchs_vec("a7;r,\ta7;r")
    );
}

#[test]
fn match4() {
    assert_eq!(
        Some(vec![
            "Jan 22 09:15:05 127.0.0.1 [S=207470958] [SID=90ae9b:28:6748965]  (N 13929029)  (#3125)gwSession[Allocated]. Handle:0000005576E58A90; Global session ID: 5ad3083ec1e86aee [Time:20-01@09:15:04.832]",
            "Jan 22 09:15:05",
            "127.0.0.1",
            "[S=207470958]",
            "[SID=90ae9b:28:6748965]",
            "(N 13929029)",
            "  (#3125)gwSession[Allocated]. Handle:0000005576E58A90; Global session ID: 5ad3083ec1e86aee",
            "(#3125)gwSession[Allocated]. Handle:0000005576E58A90; Global session ID: 5ad3083ec1e86aee",
            "[Time:20-01@09:15:04.832]"
        ]),
        RedGex::new("([A-z]{3} [\\d]{2} [\\d]{1,2}:[\\d]{1,2}:[\\d]{1,2}) ([\\d]{1,3}\\.[\\d]{1,3}\\.[\\d]{1,3}\\.[\\d]{1,3}) (\\[S\\=[\\d]{9}\\]) (\\[[A-z]ID=.{1,18}\\])\\s{1,3}(\\(N\\s[\\d]{5,20}\\))?(\\s+(.*))\\s{1,3}?(\\[Time:.*\\])?")
        .first_match(
            "Jan 22 09:15:05 127.0.0.1 [S=207470958] [SID=90ae9b:28:6748965]  (N 13929029)  (#3125)gwSession[Allocated]. Handle:0000005576E58A90; Global session ID: 5ad3083ec1e86aee [Time:20-01@09:15:04.832]"
        )
    );
}
