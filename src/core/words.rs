//! How a count reads in what flot says.

/// `count` of `noun`, as many as there are: `1 mutant`, `2 mutants`.
pub fn counted(count: usize, noun: &str) -> String {
    counted_as(count, noun, &format!("{noun}s"))
}

/// `count` of a noun whose plural is not its singular and an `s`:
/// `1 try`, `2 tries`.
pub fn counted_as(count: usize, one: &str, many: &str) -> String {
    match count {
        1 => format!("{count} {one}"),
        _ => format!("{count} {many}"),
    }
}
