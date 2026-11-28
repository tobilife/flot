//! Whether code calls something that removes, moves or writes files.

use super::*;

#[test]
fn code_that_changes_files_is_told_by_its_calls() {
    for code in [
        "import shutil; shutil.rmtree(d)",
        "os.remove(p)",
        "Path(p).write_text('')",
        "require('fs').rmSync(d, {recursive: true})",
        "fs.createWriteStream(p)",
        "FileUtils.rm_rf(d)",
        "subprocess.run(['rm', '-rf', d])",
        "open(p, 'w')",
        "open(p, \"ab\")",
        "open(F, '>x')",
        "fs.appendFileSync(p, s)",
    ] {
        assert!(changes_files(code), "{code}");
    }
    for code in [
        "for d in ('scripts', 'tests'): print(sorted(os.listdir(d)))",
        "cache_dir = os.path.join(root, 'cache'); load_dataset(n, cache_dir=cache_dir)",
        "print(open(p).read())",
        "open(p, 'r')",
        "require('fs').readdirSync('.github')",
        "import term",
    ] {
        assert!(!changes_files(code), "{code}");
    }
}
