pub mod apps;
pub mod discover;
pub mod pack;
pub mod parsers;
pub mod search;

#[cfg(test)]
mod smoke {
    #[test]
    fn it_builds() {
        assert_eq!(2 + 2, 4);
    }
}
