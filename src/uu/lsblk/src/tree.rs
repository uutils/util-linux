use clap::builder::OsStr;
use std::fmt::Write;

use crate::block::{Block, BlockType};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColumnName {
    Name,
    MajMin,
    Rm,
    Size,
    Ro,
    Type,
    Mountpoints,
    FsType,
    Unknown,
}

impl ColumnName {
    fn format_block(&self, block: &Block) -> String {
        match self {
            Self::Name => block.name().into(),
            Self::MajMin => format!("{}:{}", block.major(), block.minor()),
            Self::Size => block.humanize_size(),
            Self::Type => block.block_type().to_string(),
            Self::Ro => (block.is_read_only() as u8).to_string(),
            Self::Rm => (block.is_removable() as u8).to_string(),
            Self::Mountpoints => block.mountpoint().to_str().unwrap().to_string(),
            Self::FsType => block.fs_type(),
            _ => "".into(),
        }
    }

    pub fn gen_column(&self, tree: &BlockTree, is_first: bool) -> (String, usize) {
        let col_name = self.to_string();
        let root_val = self.format_block(tree.root().as_ref().unwrap().block());

        let mut col_size = col_name.chars().count().max(root_val.chars().count());
        let mut lines = Vec::with_capacity(tree.children.len() + 2);
        lines.push(col_name);
        lines.push(root_val.to_owned());

        let n_children = tree.children.len();
        for (i, child) in tree.children.iter().enumerate() {
            let raw = self.format_block(child.block());
            let cell = if is_first {
                tree.format_node(&raw, i, n_children)
            } else {
                raw.to_owned()
            };

            col_size = col_size.max(cell.chars().count());
            lines.push(cell);
        }

        (lines.join("\n"), col_size + 2)
    }
}

impl std::fmt::Display for ColumnName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self {
            Self::Name => f.write_str("NAME"),
            Self::MajMin => f.write_str("MAJ:MIN"),
            Self::Rm => f.write_str("RM"),
            Self::Size => f.write_str("SIZE"),
            Self::Ro => f.write_str("RO"),
            Self::Type => f.write_str("TYPE"),
            Self::Mountpoints => f.write_str("MOUNTPOINTS"),
            Self::FsType => f.write_str("FSTYPE"),
            Self::Unknown => f.write_str("UNKNOWN"),
        }
    }
}

impl From<String> for ColumnName {
    fn from(value: String) -> Self {
        match value.as_str() {
            "NAME" => ColumnName::Name,
            "MAJ:MIN" => ColumnName::MajMin,
            "RM" => ColumnName::Rm,
            "SIZE" => ColumnName::Size,
            "RO" => ColumnName::Ro,
            "TYPE" => ColumnName::Type,
            "MOUNTPOINTS" => ColumnName::Mountpoints,
            "FSTYPE" => ColumnName::FsType,
            _ => ColumnName::Unknown,
        }
    }
}

impl From<ColumnName> for OsStr {
    fn from(value: ColumnName) -> Self {
        match value {
            ColumnName::Name => OsStr::from("NAME"),
            ColumnName::MajMin => OsStr::from("MAJ:MIN"),
            ColumnName::Rm => OsStr::from("RM"),
            ColumnName::Size => OsStr::from("SIZE"),
            ColumnName::Ro => OsStr::from("RO"),
            ColumnName::Type => OsStr::from("TYPE"),
            ColumnName::Mountpoints => OsStr::from("MOUNTPOINTS"),
            ColumnName::FsType => OsStr::from("FSTYPE"),
            ColumnName::Unknown => OsStr::from("UNKNOWN"),
        }
    }
}

/// Block wrapper for the tree
pub struct BlockNode {
    data: Block,
}

impl BlockNode {
    pub fn new(data: Block) -> Self {
        Self { data }
    }

    pub fn block(&self) -> &Block {
        &self.data
    }
}

pub struct BlockTree {
    root: Option<BlockNode>,
    children: Vec<BlockNode>,
}

impl Default for BlockTree {
    fn default() -> Self {
        Self::new()
    }
}

impl BlockTree {
    const BRANCHES: [&str; 3] = ["└─", "├─", "│ "];

    pub fn new() -> Self {
        Self {
            root: None,
            children: Vec::new(),
        }
    }

    fn set_root(&mut self, root: BlockNode) {
        self.root = Some(root);
    }

    fn add_child(&mut self, child: BlockNode) {
        self.children.push(child);
    }

    pub fn root(&self) -> &Option<BlockNode> {
        &self.root
    }

    pub fn children(&self) -> &Vec<BlockNode> {
        &self.children
    }

    pub fn build_tree_from_vec(blocks: Vec<Block>) -> BlockTree {
        let mut tree = Self::new();

        for block in blocks {
            let is_disk = block.block_type() == BlockType::Disk;
            let node = BlockNode::new(block);
            if is_disk {
                tree.set_root(node);
            } else {
                tree.add_child(node);
            }
        }

        tree
    }

    pub fn format_node(&self, suffix: &str, index: usize, child_len: usize) -> String {
        let is_last = index == child_len - 1;

        let branch = if is_last {
            Self::BRANCHES[0]
        } else {
            Self::BRANCHES[1]
        };

        format!("{branch}{}", suffix)
    }

    pub fn traverse(&self, column_list: &[ColumnName]) {
        if self.root.is_none() {
            println!("Uninitialized tree");
            return;
        }

        // 1. Generate all columns first: (multi_line_text, col_width_with_gap)
        let rendered: Vec<(String, usize)> = column_list
            .iter()
            .enumerate()
            .map(|(i, column)| column.gen_column(self, i == 0))
            .collect();

        // 2. Split each column into individual row slices
        let columns: Vec<(Vec<&str>, usize)> = rendered
            .iter()
            .map(|(col, width)| (col.lines().collect(), *width))
            .collect();

        let row_count = columns.first().map_or(0, |(lines, _)| lines.len());

        // 3. Print horizontally row-by-row
        for row in 0..row_count {
            let mut line = String::new();
            for (col_idx, (lines, width)) in columns.iter().enumerate() {
                let cell = lines.get(row).copied().unwrap_or("");
                if col_idx == columns.len() - 1 {
                    // Omit trailing padding on the final column
                    line.push_str(cell);
                } else {
                    // `width` from `gen_column` already includes the +2 spacing gap
                    let _ = write!(line, "{cell:<width$}");
                }
            }
            println!("{line}");
        }
    }
}
