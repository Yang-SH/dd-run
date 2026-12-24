    use super::*;

    /// N9：vendor 目录四家 Chromium 系（Chrome / Edge / Brave / Vivaldi，
    /// 同构 `User Data` 布局）。
    #[test]
    fn vendor_dirs_cover_four_chromium_vendors() {
        let local = Path::new(r"C:\Users\u\AppData\Local");
        let dirs = vendor_dirs(local);
        assert_eq!(dirs.len(), 4);
        let names: Vec<&str> = dirs.iter().map(|(_, b)| *b).collect();
        assert_eq!(names, vec!["Chrome", "Edge", "Brave", "Vivaldi"]);
        assert!(dirs[0].0.ends_with(r"Google\Chrome\User Data"));
        assert!(dirs[1].0.ends_with(r"Microsoft\Edge\User Data"));
        assert!(dirs[2]
            .0
            .ends_with(r"BraveSoftware\Brave-Browser\User Data"));
        assert!(dirs[3].0.ends_with(r"Vivaldi\User Data"));
    }
