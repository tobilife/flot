use super::{versioned, without};

#[test]
fn a_file_is_given_without_the_lines_of_its_runs() {
    let text = "a\nb\nc\nd\ne";
    assert_eq!(without(text, &[(2, 3)]), "a\nd\ne");
    assert_eq!(without(text, &[(1, 1), (5, 5)]), "b\nc\nd\n");
    assert_eq!(without(text, &[]), text);
    assert_eq!(without(text, &[(1, 5)]), "");
}

#[test]
fn the_version_is_the_module_s_the_binary_records_else_as_gremlins_says_it() {
    let built = "gremlins version dev linux/amd64\n/home/u/go/bin/gremlins: go1.27.4\n\tpath\tgithub.com/go-gremlins/gremlins/cmd/gremlins\n\tmod\tgithub.com/go-gremlins/gremlins\tv0.7.0\th1:abc=\n";
    assert_eq!(versioned(built).as_deref(), Some("0.7.0"));
    let released = "gremlins version v0.6.0 linux/amd64\n";
    assert_eq!(versioned(released).as_deref(), Some("0.6.0"));
    let dev = "gremlins version dev linux/amd64\ngo: not a go binary\n";
    assert_eq!(versioned(dev).as_deref(), Some("dev"));
    // What does not say it is gremlins is none.
    let other = "\tmod\tgithub.com/go-gremlins/gremlins\tv0.7.0\n";
    assert_eq!(versioned(other), None);
}
