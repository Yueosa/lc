use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;

use crate::domain::{Annotation, Kind};

use super::{Entry, FileSystem, Projects, Store, Target};

pub type Tree = BTreeMap<PathBuf, Vec<(Entry, Option<Annotation>)>>;

impl<F: FileSystem, S: Store> Projects<F, S> {
    pub fn annotation_tree(
        &self,
        target: &Target,
        max_depth: usize,
        include: impl Fn(&std::ffi::OsStr) -> bool,
    ) -> io::Result<Tree> {
        let mut nodes = BTreeMap::new();
        for (relative, record) in self.store.read(&target.root)? {
            let absolute = target.root.join(&relative);
            let Ok(local) = absolute.strip_prefix(&target.entry.path) else {
                continue;
            };
            let depth = local.components().count();
            if relative == std::path::Path::new(".")
                || depth == 0
                || depth > max_depth
                || !local.components().all(|part| include(part.as_os_str()))
                || (record.comment.is_none() && record.description.is_none())
            {
                continue;
            }
            match self.owner(&target.root, &relative) {
                Ok(owner) if owner == target.root => {}
                _ => continue,
            }
            let entry = match self.fs.resolve(&absolute) {
                Ok(entry) if entry.path == absolute => entry,
                _ => continue,
            };
            nodes.insert(absolute.clone(), (entry, Some(record)));
            for parent in absolute.ancestors().skip(1).take(depth - 1) {
                if nodes.contains_key(parent) {
                    break;
                }
                nodes.insert(parent.to_owned(), (self.fs.resolve(parent)?, None));
            }
        }
        let mut tree = Tree::new();
        for (path, node) in nodes {
            if let Some(parent) = path.parent() {
                tree.entry(parent.to_owned()).or_default().push(node);
            }
        }
        for siblings in tree.values_mut() {
            siblings.sort_by_key(|(entry, _)| entry.kind != Kind::Directory);
        }
        Ok(tree)
    }
}
