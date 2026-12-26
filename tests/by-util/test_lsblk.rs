// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use uutests::new_ucmd;

#[cfg(unix)]
mod unix {
    use super::new_ucmd;
    use lsblk::{
        block::{Block, BlockType},
        tree::{BlockNode, BlockTree, ColumnName},
    };
    use std::cmp::Ordering;
    use std::ffi::OsString;

    #[test]
    fn test_invalid_arg() {
        new_ucmd!()
            .arg("--super-invalid-command!")
            .fails()
            .code_is(1);
    }

    #[test]
    fn test_humanize_size() {
        use lsblk::block::Block;

        let mut b = Block::new("sda", 8, 1, lsblk::block::BlockType::Disk);
        b.set_size(1024);

        assert_eq!(b.humanize_size(), "0.5M");

        b.set_size(1024 * 1024);

        assert_eq!(b.humanize_size(), "512.0M");

        b.set_size(1024 * 1024 * 2);

        assert_eq!(b.humanize_size(), "1.0G");

        b.set_size(1953525168);

        assert_eq!(b.humanize_size(), "931.5G");
    }

    #[test]
    fn test_block_new_defaults() {
        let block = Block::new("sda", 8, 0, BlockType::Disk);

        assert_eq!(block.name(), "sda");
        assert_eq!(block.major(), 8);
        assert_eq!(block.minor(), 0);
        assert_eq!(block.block_type(), BlockType::Disk);
        assert_eq!(block.mountpoint(), OsString::from(""));
        assert_eq!(block.fs_type(), "");
        assert_eq!(block.size(), 0);
        assert_eq!(block.sector_size(), 0);
        assert!(!block.is_read_only());
        assert!(!block.is_removable());
    }

    #[test]
    fn test_block_setters_and_getters() {
        let mut block = Block::new("sda", 8, 0, BlockType::Disk);

        block.set_name("sda1");
        block.set_major(8);
        block.set_minor(1);
        block.set_block_type(BlockType::Partition);
        block.set_mountpoint(OsString::from("/boot/efi"));
        block.set_fs_type(String::from("vfat"));
        block.set_size(1_998_848);
        block.set_sector_size(512);
        block.set_read_only(true);
        block.set_removable_device(true);

        assert_eq!(block.name(), "sda1");
        assert_eq!(block.major(), 8);
        assert_eq!(block.minor(), 1);
        assert_eq!(block.block_type(), BlockType::Partition);
        assert_eq!(block.mountpoint(), OsString::from("/boot/efi"));
        assert_eq!(block.fs_type(), "vfat");
        assert_eq!(block.size(), 1_998_848);
        assert_eq!(block.sector_size(), 512);
        assert!(block.is_read_only());
        assert!(block.is_removable());
    }

    #[test]
    fn test_humanize_size_boundaries() {
        let mut block = Block::new("sda", 8, 0, BlockType::Disk);

        block.set_size(0);
        assert_eq!(block.humanize_size(), "0.0M");

        block.set_size(2048);
        assert_eq!(block.humanize_size(), "1.0M");

        block.set_size(2048 * 1024 - 1024);
        assert_eq!(block.humanize_size(), "1023.5M");

        block.set_size(2048 * 1024);
        assert_eq!(block.humanize_size(), "1.0G");

        block.set_size(2048 * 1024 * 1024);
        assert_eq!(block.humanize_size(), "1.0T");

        // >= 1024 TiB falls back to raw total_sectors string
        block.set_size(2 * 1024usize.pow(4));
        assert_eq!(block.humanize_size(), "1099511627776");
    }

    #[test]
    fn test_block_ordering() {
        let sda = Block::new("sda", 8, 0, BlockType::Disk);
        let sda1 = Block::new("sda1", 8, 1, BlockType::Partition);
        let sda2 = Block::new("sda2", 8, 2, BlockType::Partition);
        let nvme0n1 = Block::new("nvme0n1", 255, 0, BlockType::Disk);

        let mut devices = vec![&nvme0n1, &sda2, &sda, &sda1];
        devices.sort();

        assert_eq!(devices, vec![&sda, &sda1, &sda2, &nvme0n1]);
        assert_eq!(sda.cmp(&sda), Ordering::Equal);
        assert!(sda < sda1);
        assert!(sda2 < nvme0n1);
    }

    #[test]
    fn test_display_and_string_conversions() {
        let disk = Block::new("sda", 8, 0, BlockType::Disk);
        let part = Block::new("sda1", 8, 1, BlockType::Partition);

        assert_eq!(disk.to_string(), "sda");
        assert_eq!(String::from(disk), "sda");

        assert_eq!(BlockType::Disk.to_string(), "disk");
        assert_eq!(BlockType::Partition.to_string(), "part");
        assert_eq!(String::from(part.block_type()), "part");
    }

    fn sample_tree() -> BlockTree {
        let mut disk = Block::new("sda", 8, 0, BlockType::Disk);
        disk.set_size(2048); // 1.0M

        let mut part1 = Block::new("sda1", 8, 1, BlockType::Partition);
        part1.set_size(2048); // 1.0M
        part1.set_mountpoint(OsString::from("/boot"));
        part1.set_fs_type(String::from("ext4"));

        let mut part2 = Block::new("sda2", 8, 2, BlockType::Partition);
        part2.set_size(2048 * 1024); // 1.0G
        part2.set_removable_device(true);
        part2.set_read_only(true);
        part2.set_mountpoint(OsString::from("/"));
        part2.set_fs_type(String::from("btrfs"));

        BlockTree::build_tree_from_vec(vec![disk, part1, part2])
    }

    #[test]
    fn test_column_name_display_and_conversions() {
        let cases = [
            (ColumnName::Name, "NAME"),
            (ColumnName::MajMin, "MAJ:MIN"),
            (ColumnName::Rm, "RM"),
            (ColumnName::Size, "SIZE"),
            (ColumnName::Ro, "RO"),
            (ColumnName::Type, "TYPE"),
            (ColumnName::Mountpoints, "MOUNTPOINTS"),
            (ColumnName::FsType, "FSTYPE"),
            (ColumnName::Unknown, "UNKNOWN"),
        ];

        for (variant, label) in cases {
            assert_eq!(variant.to_string(), label);
            assert_eq!(ColumnName::from(String::from(label)), variant);
        }

        // Unrecognized or lowercase names map to Unknown
        assert_eq!(ColumnName::from(String::from("name")), ColumnName::Unknown);
        assert_eq!(
            ColumnName::from(String::from("INVALID")),
            ColumnName::Unknown
        );
    }

    #[test]
    fn test_block_node_and_empty_tree() {
        let block = Block::new("nvme0n1", 255, 0, BlockType::Disk);
        let node = BlockNode::new(block);
        assert_eq!(node.block().name(), "nvme0n1");

        let default_tree = BlockTree::default();
        assert!(default_tree.root().is_none());
        assert!(default_tree.children().is_empty());

        let empty_built = BlockTree::build_tree_from_vec(Vec::new());
        assert!(empty_built.root().is_none());
        assert!(empty_built.children().is_empty());
    }

    #[test]
    fn test_build_tree_from_vec() {
        let tree = sample_tree();

        assert_eq!(tree.root().as_ref().unwrap().block().name(), "sda");
        assert_eq!(tree.children().len(), 2);
        assert_eq!(tree.children()[0].block().name(), "sda1");
        assert_eq!(tree.children()[1].block().name(), "sda2");
    }

    #[test]
    fn test_format_node_branches() {
        let tree = BlockTree::new();

        assert_eq!(tree.format_node("sda1", 0, 3), "├─sda1");
        assert_eq!(tree.format_node("sda2", 1, 3), "├─sda2");
        assert_eq!(tree.format_node("sda3", 2, 3), "└─sda3");
        assert_eq!(tree.format_node("sda1", 0, 1), "└─sda1");
    }

    #[test]
    fn test_gen_column_with_and_without_tree_prefix() {
        let tree = sample_tree();

        let (col, width) = ColumnName::Name.gen_column(&tree, true);
        assert_eq!(col, "NAME\nsda\n├─sda1\n└─sda2");
        assert_eq!(width, 8); // max("NAME"=4, "sda"=3, "├─sda1"=6, "└─sda2"=6) + 2

        // Subsequent column omits tree connectors
        let (col_plain, width_plain) = ColumnName::Name.gen_column(&tree, false);
        assert_eq!(col_plain, "NAME\nsda\nsda1\nsda2");
        assert_eq!(width_plain, 6); // max(4, 3, 4, 4) + 2
    }

    #[test]
    fn test_gen_column_all_variants() {
        let tree = sample_tree();

        assert_eq!(
            ColumnName::MajMin.gen_column(&tree, false),
            (String::from("MAJ:MIN\n8:0\n8:1\n8:2"), 9)
        );
        assert_eq!(
            ColumnName::Rm.gen_column(&tree, false),
            (String::from("RM\n0\n0\n1"), 4)
        );
        assert_eq!(
            ColumnName::Size.gen_column(&tree, false),
            (String::from("SIZE\n1.0M\n1.0M\n1.0G"), 6)
        );
        assert_eq!(
            ColumnName::Ro.gen_column(&tree, false),
            (String::from("RO\n0\n0\n1"), 4)
        );
        assert_eq!(
            ColumnName::Type.gen_column(&tree, false),
            (String::from("TYPE\ndisk\npart\npart"), 6)
        );
        assert_eq!(
            ColumnName::Mountpoints.gen_column(&tree, false),
            (String::from("MOUNTPOINTS\n\n/boot\n/"), 13)
        );
        assert_eq!(
            ColumnName::FsType.gen_column(&tree, false),
            (String::from("FSTYPE\n\next4\nbtrfs"), 8)
        );
        assert_eq!(
            ColumnName::Unknown.gen_column(&tree, false),
            (String::from("UNKNOWN\n\n\n"), 9)
        );
    }

    #[test]
    fn test_traverse_does_not_panic() {
        let empty = BlockTree::new();
        empty.traverse(&[ColumnName::Name, ColumnName::Size]);

        let tree = sample_tree();
        tree.traverse(&[]);
        tree.traverse(&[
            ColumnName::Name,
            ColumnName::MajMin,
            ColumnName::Rm,
            ColumnName::Size,
            ColumnName::Ro,
            ColumnName::Type,
            ColumnName::Mountpoints,
        ]);
    }
}
