//! Einträge endgültig löschen. Erst erfassen, dann genau das Erfasste löschen.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Alles, was mit einem Eintrag gelöscht wird, in der Reihenfolge des Löschens.
#[derive(Debug)]
pub struct Deletion {
    pub name: String,
    targets: Vec<Target>,
}

#[derive(Debug)]
struct Target {
    path: PathBuf,
    is_dir: bool,
}

#[derive(Debug)]
pub struct Failure {
    pub path: PathBuf,
    pub error: io::Error,
    /// Anzahl der Einträge, die vor dem Fehler gelöscht wurden.
    pub deleted: usize,
}

impl Deletion {
    /// Erfasst den Eintrag samt Inhalt, ohne etwas zu verändern.
    pub fn plan(path: &Path, name: String) -> Result<Self, Failure> {
        let mut targets = Vec::new();
        collect(path, &mut targets)?;
        Ok(Deletion { name, targets })
    }

    /// Anzahl der enthaltenen Einträge, `None` bei allem außer Verzeichnissen.
    pub fn content_count(&self) -> Option<usize> {
        let root = self.targets.last()?;
        root.is_dir.then_some(self.targets.len() - 1)
    }

    pub fn paths(&self) -> impl ExactSizeIterator<Item = &Path> {
        self.targets.iter().map(|target| target.path.as_path())
    }

    /// Löscht endgültig und stoppt beim ersten Fehler.
    pub fn execute(self) -> Result<(), Failure> {
        for (deleted, Target { path, is_dir }) in self.targets.into_iter().enumerate() {
            // remove_dir löscht nur leere Verzeichnisse und schützt so nachträglich Hinzugekommenes.
            let result = if is_dir {
                fs::remove_dir(&path)
            } else {
                fs::remove_file(&path)
            };
            result.map_err(|error| Failure {
                path,
                error,
                deleted,
            })?;
        }
        Ok(())
    }
}

/// Der Inhalt steht vor seinem Verzeichnis. Links werden nicht verfolgt.
fn collect(path: &Path, targets: &mut Vec<Target>) -> Result<(), Failure> {
    let failure = |error| Failure {
        path: path.to_path_buf(),
        error,
        deleted: 0,
    };
    let is_dir = fs::symlink_metadata(path).map_err(failure)?.is_dir();
    if is_dir {
        let mut children = fs::read_dir(path)
            .and_then(|items| {
                items
                    .map(|item| item.map(|item| item.path()))
                    .collect::<io::Result<Vec<_>>>()
            })
            .map_err(failure)?;
        children.sort();
        for child in &children {
            collect(child, targets)?;
        }
    }
    targets.push(Target {
        path: path.to_path_buf(),
        is_dir,
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn plan(path: &Path) -> Deletion {
        Deletion::plan(path, "test".into()).unwrap()
    }

    /// Verzeichnis `weg` mit Unterverzeichnis und Links auf `ziel` außerhalb.
    fn sample() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        let path = root.path();
        fs::create_dir_all(path.join("weg/unter")).unwrap();
        fs::write(path.join("weg/unter/a"), "a").unwrap();
        fs::write(path.join("weg/.b"), "b").unwrap();
        fs::create_dir(path.join("ziel")).unwrap();
        fs::write(path.join("ziel/bleibt"), "x").unwrap();
        symlink(path.join("ziel"), path.join("weg/link")).unwrap();
        root
    }

    #[test]
    fn deletes_recursively_without_following_links() {
        let root = sample();
        let deletion = plan(&root.path().join("weg"));
        let paths: Vec<_> = deletion
            .paths()
            .map(|p| p.strip_prefix(root.path()).unwrap().to_str().unwrap())
            .collect();
        assert_eq!(
            paths,
            ["weg/.b", "weg/link", "weg/unter/a", "weg/unter", "weg"]
        );
        assert_eq!(deletion.content_count(), Some(4));
        deletion.execute().unwrap();
        assert!(!root.path().join("weg").exists());
        assert!(root.path().join("ziel/bleibt").exists());
    }

    #[test]
    fn deletes_only_the_link_itself() {
        let root = sample();
        let link = root.path().join("weg/link");
        let deletion = plan(&link);
        assert_eq!(deletion.content_count(), None);
        deletion.execute().unwrap();
        assert!(!link.is_symlink());
        assert!(root.path().join("ziel/bleibt").exists());
    }

    #[test]
    fn keeps_entries_added_after_planning() {
        let root = sample();
        let deletion = plan(&root.path().join("weg"));
        let added = root.path().join("weg/unter/neu");
        fs::write(&added, "neu").unwrap();
        let failure = deletion.execute().unwrap_err();
        assert_eq!(failure.path, root.path().join("weg/unter"));
        assert_eq!(failure.deleted, 3);
        assert!(added.exists());
    }
}
