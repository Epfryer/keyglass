pub mod apps;
pub mod pack;
pub mod parsers;

#[cfg(test)]
mod smoke {
    #[test]
    fn it_builds() {
        assert_eq!(2 + 2, 4);
    }
}
