// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

mod utils;

use clap::builder::{EnumValueParser, PossibleValue};
use clap::{crate_version, Command, ValueEnum};
use clap::{Arg, ArgAction};
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::str::FromStr;
use uucore::{
    error::{UError, UIoError, UResult},
    format_usage,
};

const ABOUT: &str = "List the ranges of available memory with their online status.";
const USAGE: &str = "{} [OPTION]...";

mod options {
    pub const ALL: &str = "all";
    pub const BYTES: &str = "bytes";
    pub const JSON: &str = "json";
    pub const NOHEADINGS: &str = "noheadings";
    pub const OUTPUT: &str = "output";
    pub const OUTPUT_ALL: &str = "output-all";
    pub const PAIRS: &str = "pairs";
    pub const RAW: &str = "raw";
    pub const SPLIT: &str = "split";
    pub const SUMMARY: &str = "summary";
    pub const SYSROOT: &str = "sysroot";
}

const PATH_NAME_MEMORY: &str = "memory";
const PATH_NAME_NODE: &str = "node";
const PATH_SUB_BLOCK_SIZE_BYTES: &str = "block_size_bytes";
const PATH_SUB_REMOVABLE: &str = "removable";
const PATH_SUB_STATE: &str = "state";
const PATH_SUB_VALID_ZONES: &str = "valid_zones";
const PATH_SYS_MEMORY: &str = "/sys/devices/system/memory";

#[derive(Debug, thiserror::Error)]
enum LsmemError {
    #[error("cannot open {path}: {source}")]
    CannotOpen {
        path: &'static str,
        source: UIoError,
    },
    #[error("This system does not support memory blocks")]
    MemoryBlocksUnsupported,
    #[error("failed to read memory block size")]
    InvalidBlockSize,
    #[error("failed to read memory block size: {0}")]
    ReadBlockSize(#[source] UIoError),
    #[error("Failed to read {}", .0.display())]
    EmptyBlockDir(PathBuf),
    #[error("Failed to read {}: {source}", path.display())]
    ReadBlockDir { path: PathBuf, source: UIoError },
    #[error("Failed to open {name}: {source}")]
    OpenBlock { name: String, source: UIoError },
    #[error("unknown column: {0}")]
    UnknownColumn(String),
}

impl UError for LsmemError {}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Column {
    Range,
    Size,
    State,
    Removable,
    Block,
    Node,
    Zones,
}

impl ValueEnum for Column {
    fn value_variants<'a>() -> &'a [Self] {
        &[
            Column::Range,
            Column::Size,
            Column::State,
            Column::Removable,
            Column::Block,
            Column::Node,
            Column::Zones,
        ]
    }

    fn to_possible_value(&self) -> Option<PossibleValue> {
        Some(PossibleValue::new(self.get_name()))
    }
}

/// Default columns to display if none are explicitly specified.
const DEFAULT_COLUMNS: &[Column] = &[
    Column::Range,
    Column::Size,
    Column::State,
    Column::Removable,
    Column::Block,
];

impl FromStr for Column {
    type Err = ();

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        Column::value_variants()
            .iter()
            .copied()
            .find(|col| col.get_name().eq_ignore_ascii_case(input))
            .ok_or(())
    }
}

/// Parses a comma-separated list of column names (case-insensitively).
fn parse_column_list(list: &str) -> Result<Vec<Column>, LsmemError> {
    let mut columns = Vec::new();
    let mut rest = list;
    loop {
        let (name, next) = match rest.split_once(',') {
            Some((name, next)) => (name, Some(next)),
            None => (rest, None),
        };
        // util-linux lsmem reports the rest of the list starting at the unknown name.
        let column = name
            .parse::<Column>()
            .map_err(|()| LsmemError::UnknownColumn(rest.to_owned()))?;
        columns.push(column);
        match next {
            Some(next) => rest = next,
            None => break,
        }
    }
    Ok(columns)
}

impl Column {
    fn get_name(self) -> &'static str {
        match self {
            Column::Range => "RANGE",
            Column::Size => "SIZE",
            Column::State => "STATE",
            Column::Removable => "REMOVABLE",
            Column::Block => "BLOCK",
            Column::Node => "NODE",
            Column::Zones => "ZONES",
        }
    }

    fn get_float_right(self) -> bool {
        self != Column::Range
    }

    fn get_width_hint(self) -> usize {
        if self == Column::Size {
            5
        } else {
            self.get_name().len()
        }
    }

    fn get_help(self) -> &'static str {
        match self {
            Column::Range => "start and end address of the memory range",
            Column::Size => "size of the memory range",
            Column::State => "online status of the memory range",
            Column::Removable => "memory is removable",
            Column::Block => "memory block number or blocks range",
            Column::Node => "numa node of memory",
            Column::Zones => "valid zones for the memory range",
        }
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum ZoneId {
    ZoneDma,
    ZoneDma32,
    ZoneNormal,
    ZoneHighmem,
    ZoneMovable,
    ZoneDevice,
    ZoneNone,
    ZoneUnknown,
    MaxNrZones,
}

impl core::fmt::Display for ZoneId {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        let name = match self {
            ZoneId::ZoneDma => "DMA",
            ZoneId::ZoneDma32 => "DMA32",
            ZoneId::ZoneNormal => "Normal",
            ZoneId::ZoneHighmem => "Highmem",
            ZoneId::ZoneMovable => "Movable",
            ZoneId::ZoneDevice => "Device",
            ZoneId::ZoneNone => "None",
            ZoneId::ZoneUnknown => "Unknown",
            ZoneId::MaxNrZones => "MAX_NR_ZONES",
        };
        f.write_str(name)
    }
}

impl FromStr for ZoneId {
    type Err = ();

    fn from_str(input: &str) -> Result<ZoneId, Self::Err> {
        match input.to_ascii_lowercase().as_str() {
            "dma" => Ok(ZoneId::ZoneDma),
            "dma32" => Ok(ZoneId::ZoneDma32),
            "normal" => Ok(ZoneId::ZoneNormal),
            "highmem" => Ok(ZoneId::ZoneHighmem),
            "movable" => Ok(ZoneId::ZoneMovable),
            "device" => Ok(ZoneId::ZoneDevice),
            "none" => Ok(ZoneId::ZoneNone),
            "unknown" => Ok(ZoneId::ZoneUnknown),
            _ => Err(()),
        }
    }
}

#[derive(PartialEq, Clone)]
enum MemoryState {
    Online,
    Offline,
    GoingOffline,
    Unknown,
}

impl core::fmt::Display for MemoryState {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        match self {
            MemoryState::Online => write!(f, "online"),
            MemoryState::Offline => write!(f, "offline"),
            MemoryState::GoingOffline => write!(f, "going-offline"),
            MemoryState::Unknown => write!(f, "unknown"),
        }
    }
}

impl FromStr for MemoryState {
    type Err = ();
    fn from_str(input: &str) -> Result<MemoryState, Self::Err> {
        match input {
            "online" => Ok(MemoryState::Online),
            "offline" => Ok(MemoryState::Offline),
            "going-offline" => Ok(MemoryState::GoingOffline),
            _ => Err(()),
        }
    }
}

#[derive(Clone)]
struct MemoryBlock {
    index: u64,
    count: u64,
    state: MemoryState,
    node: i32,
    nr_zones: usize,
    zones: [ZoneId; ZoneId::MaxNrZones as usize],
    removable: bool,
}

impl MemoryBlock {
    fn new() -> Self {
        MemoryBlock {
            index: 0,
            count: 0,
            state: MemoryState::Unknown,
            node: 0,
            nr_zones: 0,
            zones: [ZoneId::ZoneUnknown; ZoneId::MaxNrZones as usize],
            removable: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Summary {
    Never,
    Always,
    Only,
}

impl ValueEnum for Summary {
    fn value_variants<'a>() -> &'a [Self] {
        &[Summary::Never, Summary::Always, Summary::Only]
    }

    fn to_possible_value(&self) -> Option<PossibleValue> {
        match self {
            Summary::Never => Some(PossibleValue::new("never").help("never show summary")),
            Summary::Always => Some(PossibleValue::new("always").help("always show summary")),
            Summary::Only => Some(PossibleValue::new("only").help("show summary only")),
        }
    }
}

#[derive(Default)]
struct TableRow {
    range: String,
    size: String,
    state: String,
    removable: String,
    block: String,
    node: String,
    zones: String,
}

impl TableRow {
    fn get_value(&self, column: Column) -> &str {
        match column {
            Column::Range => &self.range,
            Column::Size => &self.size,
            Column::State => &self.state,
            Column::Removable => &self.removable,
            Column::Block => &self.block,
            Column::Node => &self.node,
            Column::Zones => &self.zones,
        }
    }
}

struct Options {
    // Set by command-line arguments
    all: bool,
    bytes: bool,
    columns: Vec<Column>,
    noheadings: bool,
    json: bool,
    pairs: bool,
    raw: bool,
    split_by_node: bool,
    split_by_removable: bool,
    split_by_state: bool,
    split_by_zones: bool,
    /// Default to PATH_SYS_MEMORY, but a prefix can be prepended
    sysmem: String,

    // Set by read_info
    have_nodes: bool,
    have_zones: bool,

    // Computed from flags above
    want_summary: bool,
    want_table: bool,
}

#[derive(Default)]
struct Lsmem {
    blocks: Vec<MemoryBlock>,
    block_size: u64,
    mem_online: u64,
    mem_offline: u64,
}

impl Options {
    fn new() -> Options {
        Options {
            all: false,
            bytes: false,
            columns: Vec::default(),
            noheadings: false,
            json: false,
            pairs: false,
            raw: false,
            split_by_node: false,
            split_by_removable: false,
            split_by_state: false,
            split_by_zones: false,
            sysmem: Path::new(PATH_SYS_MEMORY).display().to_string(),

            have_nodes: false,
            have_zones: false,

            want_summary: true, // default true
            want_table: true,   // default true
        }
    }
}

fn read_info(lsmem: &mut Lsmem, opts: &mut Options) -> Result<(), LsmemError> {
    let sysmem = Path::new(&opts.sysmem);
    fs::metadata(sysmem).map_err(|err| LsmemError::CannotOpen {
        path: PATH_SYS_MEMORY,
        source: err.into(),
    })?;

    let path_block_size = sysmem.join(PATH_SUB_BLOCK_SIZE_BYTES);
    let block_size_raw = match fs::read_to_string(&path_block_size) {
        Ok(content) => content,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return Err(LsmemError::MemoryBlocksUnsupported);
        }
        Err(err) => return Err(LsmemError::ReadBlockSize(err.into())),
    };
    lsmem.block_size =
        u64::from_str_radix(block_size_raw.trim(), 16).map_err(|_| LsmemError::InvalidBlockSize)?;

    let dirs = get_block_paths(sysmem)?;
    for (_, path) in &dirs {
        // util-linux enables NODE if any block has a node<N> entry.
        if !opts.have_nodes && memory_block_get_node(path)? != -1 {
            opts.have_nodes = true;
        }
        if !opts.have_zones && path.join(PATH_SUB_VALID_ZONES).exists() {
            opts.have_zones = true;
        }
        if opts.have_nodes && opts.have_zones {
            break;
        }
    }

    for (index, path) in &dirs {
        let blk = memory_block_read_attrs(opts, path, *index)?;
        if blk.state == MemoryState::Online {
            lsmem.mem_online += lsmem.block_size;
        } else {
            lsmem.mem_offline += lsmem.block_size;
        }
        match lsmem.blocks.last_mut() {
            Some(curr) if is_mergeable(curr, opts, &blk) => curr.count += 1,
            _ => lsmem.blocks.push(blk),
        }
    }
    Ok(())
}

/// Returns the `memory<N>` entries in `dir`, sorted by block index.
fn get_block_paths(dir: &Path) -> Result<Vec<(u64, PathBuf)>, LsmemError> {
    let read_err = |err: io::Error| LsmemError::ReadBlockDir {
        path: dir.to_path_buf(),
        source: err.into(),
    };
    let entries = fs::read_dir(dir).map_err(read_err)?;
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(read_err)?;
        // Match util-linux's memory_block_filter: "memory" followed by digits only.
        if let Some(index) = parse_prefixed_id(&entry.file_name(), PATH_NAME_MEMORY) {
            paths.push((index, entry.path()));
        }
    }
    if paths.is_empty() {
        return Err(LsmemError::EmptyBlockDir(dir.to_path_buf()));
    }
    paths.sort_by_key(|(index, _)| *index);
    Ok(paths)
}

fn is_mergeable(curr_block: &MemoryBlock, opts: &Options, blk: &MemoryBlock) -> bool {
    if opts.all {
        return false;
    }
    if curr_block.index + curr_block.count != blk.index {
        return false;
    }
    if opts.split_by_state && curr_block.state != blk.state {
        return false;
    }
    if opts.split_by_removable && curr_block.removable != blk.removable {
        return false;
    }
    if opts.split_by_node && opts.have_nodes && (curr_block.node != blk.node) {
        return false;
    }
    if opts.split_by_zones && opts.have_zones {
        if curr_block.nr_zones != blk.nr_zones {
            return false;
        }
        for i in 0..curr_block.nr_zones {
            if curr_block.zones[i] == ZoneId::ZoneUnknown || curr_block.zones[i] != blk.zones[i] {
                return false;
            }
        }
    }
    true
}

/// Parses `<prefix><digits>` with non-empty ASCII digits (rejecting signs).
fn parse_prefixed_id<T: FromStr>(name: &OsStr, prefix: &str) -> Option<T> {
    let suffix = name.to_str()?.strip_prefix(prefix)?;
    (!suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()))
        .then(|| suffix.parse().ok())
        .flatten()
}

/// Returns the NUMA node of the memory block at `path`, or -1 if it has none.
fn memory_block_get_node(path: &Path) -> Result<i32, LsmemError> {
    let entries = fs::read_dir(path).map_err(|err| LsmemError::OpenBlock {
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        source: err.into(),
    })?;
    for entry in entries {
        // util-linux's readdir loop stops on error without failing.
        let Ok(entry) = entry else {
            break;
        };
        // Match by name without stat() so dangling sysfs symlinks work.
        if let Some(node) = parse_prefixed_id(&entry.file_name(), PATH_NAME_NODE) {
            return Ok(node);
        }
    }
    Ok(-1)
}

fn memory_block_read_attrs(
    opts: &Options,
    path: &Path,
    index: u64,
) -> Result<MemoryBlock, LsmemError> {
    let mut blk = MemoryBlock::new();
    blk.count = 1;
    blk.state = MemoryState::Unknown;
    blk.index = index;

    // util-linux treats missing or unparsable removable files as non-removable.
    blk.removable = read_optional_i32(&path.join(PATH_SUB_REMOVABLE)) == Some(1);

    // Keep the default state if the state file is missing or unrecognized.
    if let Some(state) = read_optional_string(&path.join(PATH_SUB_STATE))
        .and_then(|state| MemoryState::from_str(&state).ok())
    {
        blk.state = state;
    }

    if opts.have_nodes {
        blk.node = memory_block_get_node(path)?;
    }

    blk.nr_zones = 0;
    if opts.have_zones {
        // Missing, unreadable, or empty valid_zones means no zones.
        if let Some(zones) = read_optional_string(&path.join(PATH_SUB_VALID_ZONES)) {
            // util-linux uses strtok(" "), which skips empty tokens between spaces.
            for zone in zones
                .split(' ')
                .filter(|zone| !zone.is_empty())
                .take(ZoneId::MaxNrZones as usize)
            {
                blk.zones[blk.nr_zones] = ZoneId::from_str(zone).unwrap_or(ZoneId::ZoneUnknown);
                blk.nr_zones += 1;
            }
        }
    }
    Ok(blk)
}

fn create_table_rows(lsmem: &Lsmem, opts: &Options) -> Vec<TableRow> {
    let mut table_rows = Vec::<TableRow>::new();

    for blk in &lsmem.blocks {
        let mut row = TableRow::default();

        // Range
        let start = blk.index * lsmem.block_size;
        let size = blk.count * lsmem.block_size;
        row.range = format!("0x{:016x}-0x{:016x}", start, start + size - 1);

        // Size
        row.size = if opts.bytes {
            format!("{}", blk.count * lsmem.block_size)
        } else {
            utils::size_to_human_string(blk.count * lsmem.block_size)
        };

        // State (util-linux abbreviates going-offline, unlike the kernel)
        row.state = match blk.state {
            MemoryState::Online => MemoryState::Online.to_string(),
            MemoryState::Offline => MemoryState::Offline.to_string(),
            MemoryState::GoingOffline => "on->off".to_string(),
            MemoryState::Unknown => "?".to_string(),
        };

        // Removable (util-linux leaves it empty for blocks that aren't online)
        row.removable = if blk.state != MemoryState::Online {
            String::new()
        } else if blk.removable {
            "yes".to_string()
        } else {
            "no".to_string()
        };

        // Block
        row.block = if blk.count == 1 {
            format!("{}", blk.index)
        } else {
            format!("{}-{}", blk.index, blk.index + blk.count - 1)
        };

        // Node
        if opts.have_nodes {
            row.node = format!("{}", blk.node);
        }

        // Zones (including unrecognized ones, shown as "Unknown")
        if opts.have_zones {
            row.zones = blk.zones[..blk.nr_zones]
                .iter()
                .map(|zone| zone.to_string())
                .collect::<Vec<String>>()
                .join("/");
        }

        table_rows.push(row);
    }
    table_rows
}

fn format_cell(value: &str, column: Column, width: usize, is_last: bool) -> String {
    // util-linux lsmem omits trailing padding on the last column, including empty right-aligned cells.
    if is_last && (!column.get_float_right() || value.is_empty()) {
        value.to_owned()
    } else if column.get_float_right() {
        format!("{value:>width$}")
    } else {
        format!("{value:<width$}")
    }
}

fn print_table(lsmem: &Lsmem, opts: &Options) {
    let table_rows = create_table_rows(lsmem, opts);
    let mut col_widths = vec![0; opts.columns.len()];

    // Initialize column widths based on pre-defined width hints
    for (i, column) in opts.columns.iter().enumerate() {
        col_widths[i] = column.get_width_hint();
    }

    // Calculate minimum column widths based on the actual data
    for row in &table_rows {
        for (i, &column) in opts.columns.iter().enumerate() {
            col_widths[i] = col_widths[i].max(row.get_value(column).len());
        }
    }

    let last_idx = opts.columns.len().saturating_sub(1);
    if !opts.noheadings {
        let column_names = opts
            .columns
            .iter()
            .enumerate()
            .map(|(i, &column)| {
                format_cell(column.get_name(), column, col_widths[i], i == last_idx)
            })
            .collect::<Vec<_>>();
        println!("{}", column_names.join(" "));
    }

    for row in table_rows {
        let column_values = opts
            .columns
            .iter()
            .enumerate()
            .map(|(i, &column)| {
                format_cell(row.get_value(column), column, col_widths[i], i == last_idx)
            })
            .collect::<Vec<_>>();
        println!("{}", column_values.join(" "));
    }
}

fn json_value(row: &TableRow, column: Column, bytes: bool) -> serde_json::Value {
    let raw = row.get_value(column);
    match column {
        // util-linux lsmem prints REMOVABLE as false when "no" or empty (not online).
        Column::Removable => serde_json::Value::Bool(raw == "yes"),
        _ if raw.is_empty() => serde_json::Value::Null,
        Column::Node => serde_json::Value::Number(raw.parse().unwrap()),
        Column::Size if bytes => serde_json::Value::Number(raw.parse().unwrap()),
        _ => serde_json::Value::String(raw.to_owned()),
    }
}

fn print_json(lsmem: &Lsmem, opts: &Options) {
    let table_rows = create_table_rows(lsmem, opts);

    // Emit 3-space indentation and "},{" between rows directly to match util-linux lsmem.
    println!("{{");
    if table_rows.is_empty() {
        println!("   \"memory\": []");
    } else {
        println!("   \"memory\": [");
        for (row_idx, row) in table_rows.iter().enumerate() {
            if row_idx == 0 {
                println!("      {{");
            } else {
                println!("      }},{{");
            }
            for (col_idx, &column) in opts.columns.iter().enumerate() {
                let key = column.get_name().to_ascii_lowercase();
                let value = json_value(row, column, opts.bytes);
                let comma = if col_idx + 1 < opts.columns.len() {
                    ","
                } else {
                    ""
                };
                println!("         \"{key}\": {value}{comma}");
            }
        }
        println!("      }}");
        println!("   ]");
    }
    println!("}}");
}

fn print_pairs(lsmem: &Lsmem, opts: &Options) {
    let table_rows = create_table_rows(lsmem, opts);

    for row in table_rows {
        let mut pairs = Vec::new();
        for &col in &opts.columns {
            pairs.push(format!("{}=\"{}\"", col.get_name(), row.get_value(col)));
        }
        println!("{}", pairs.join(" "));
    }
}

fn print_raw(lsmem: &Lsmem, opts: &Options) {
    let table_rows = create_table_rows(lsmem, opts);

    if !opts.noheadings {
        let column_names = opts
            .columns
            .iter()
            .map(|&col| col.get_name())
            .collect::<Vec<_>>();
        println!("{}", column_names.join(" "));
    }

    for row in table_rows {
        let column_values = opts
            .columns
            .iter()
            .map(|&col| row.get_value(col))
            .collect::<Vec<_>>();
        println!("{}", column_values.join(" "));
    }
}

fn print_summary(lsmem: &Lsmem, opts: &Options) {
    if opts.bytes {
        println!("{:<32} {:>15}", "Memory block size:", lsmem.block_size);
        println!("{:<32} {:>15}", "Total online memory:", lsmem.mem_online);
        println!("{:<32} {:>15}", "Total offline memory:", lsmem.mem_offline);
    } else {
        let block_size_str = utils::size_to_human_string(lsmem.block_size);
        let mem_online_str = utils::size_to_human_string(lsmem.mem_online);
        let mem_offline_str = utils::size_to_human_string(lsmem.mem_offline);

        println!("{:<32} {:>5}", "Memory block size:", block_size_str);
        println!("{:<32} {:>5}", "Total online memory:", mem_online_str);
        println!("{:<32} {:>5}", "Total offline memory:", mem_offline_str);
    }
}

/// Reads an integer attribute, returning None if missing or unparsable.
fn read_optional_i32(path: &Path) -> Option<i32> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// Reads a trimmed string attribute, returning None if missing or unreadable.
fn read_optional_string(path: &Path) -> Option<String> {
    Some(fs::read_to_string(path).ok()?.trim().to_string())
}

#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let matches: clap::ArgMatches = uu_app().try_get_matches_from(args)?;

    let mut lsmem = Lsmem::default();
    let mut opts = Options::new();
    opts.all = matches.get_flag(options::ALL);
    opts.bytes = matches.get_flag(options::BYTES);
    opts.noheadings = matches.get_flag(options::NOHEADINGS);
    opts.json = matches.get_flag(options::JSON);
    opts.pairs = matches.get_flag(options::PAIRS);
    opts.raw = matches.get_flag(options::RAW);
    opts.columns = matches
        .get_many::<Column>(options::OUTPUT)
        .unwrap_or_default()
        .map(|c| c.to_owned())
        .collect::<Vec<Column>>();

    // Only respect --output-all if no column list were provided.
    // --output takes priority over --output-all.
    if opts.columns.is_empty() {
        if matches.get_flag(options::OUTPUT_ALL) {
            opts.columns = Column::value_variants().to_vec();
        } else {
            opts.columns = DEFAULT_COLUMNS.to_vec();
        }
    }

    let split_columns = match matches.get_one::<String>(options::SPLIT) {
        Some(split) if split.eq_ignore_ascii_case("none") => Vec::new(),
        Some(split) => parse_column_list(split.strip_prefix('+').unwrap_or(split))?,
        // Without --split, util-linux lsmem splits on the selected output columns.
        None => opts.columns.clone(),
    };

    opts.split_by_node = split_columns.contains(&Column::Node);
    opts.split_by_removable = split_columns.contains(&Column::Removable);
    opts.split_by_state = split_columns.contains(&Column::State);
    opts.split_by_zones = split_columns.contains(&Column::Zones);

    if opts.json || opts.pairs || opts.raw {
        opts.want_summary = false;
    }
    if let Some(summary) = matches.get_one::<Summary>(options::SUMMARY) {
        match summary {
            Summary::Never => opts.want_summary = false,
            Summary::Only => opts.want_table = false,
            Summary::Always => {} // Default (equivalent to if --summary wasn't provided at all)
        }
    }

    if let Some(sysroot) = matches.get_one::<String>(options::SYSROOT) {
        opts.sysmem = format!(
            "{}{}{}",
            sysroot.trim_end_matches(MAIN_SEPARATOR),
            MAIN_SEPARATOR,
            opts.sysmem.trim_start_matches(MAIN_SEPARATOR)
        );
    }

    read_info(&mut lsmem, &mut opts)?;

    if opts.want_table {
        if opts.json {
            print_json(&lsmem, &opts);
        } else if opts.pairs {
            print_pairs(&lsmem, &opts);
        } else if opts.raw {
            print_raw(&lsmem, &opts);
        } else {
            print_table(&lsmem, &opts);
        }
    }

    // Padding line between table and summary if both are shown
    if opts.want_table && opts.want_summary {
        println!();
    }

    if opts.want_summary {
        print_summary(&lsmem, &opts);
    }

    Ok(())
}

pub fn uu_app() -> Command {
    Command::new(uucore::util_name())
        .version(crate_version!())
        .about(ABOUT)
        .override_usage(format_usage(USAGE))
        .infer_long_args(true)
        .arg(
            Arg::new(options::JSON)
                .short('J')
                .long("json")
                .help("use JSON output format")
                .action(ArgAction::SetTrue)
                .conflicts_with_all([options::PAIRS, options::RAW, options::SUMMARY]),
        )
        .arg(
            Arg::new(options::PAIRS)
                .short('P')
                .long("pairs")
                .help("use key=\"value\" output format")
                .action(ArgAction::SetTrue)
                .conflicts_with_all([options::JSON, options::RAW, options::SUMMARY]),
        )
        .arg(
            Arg::new(options::ALL)
                .short('a')
                .long("all")
                .help("list each individual memory block")
                .action(ArgAction::SetTrue)
                .conflicts_with(options::SPLIT),
        )
        .arg(
            Arg::new(options::BYTES)
                .short('b')
                .long("bytes")
                .help("print SIZE in bytes rather than in human readable format")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new(options::NOHEADINGS)
                .short('n')
                .long("noheadings")
                .help("don't print headings")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new(options::OUTPUT)
                .short('o')
                .long("output")
                .help("output columns")
                .ignore_case(true)
                .action(ArgAction::Set)
                .value_name("list")
                .value_delimiter(',')
                .value_parser(EnumValueParser::<Column>::new()),
        )
        .arg(
            Arg::new(options::OUTPUT_ALL)
                .long("output-all")
                .help("output all columns")
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new(options::RAW)
                .short('r')
                .long("raw")
                .help("use raw output format")
                .action(ArgAction::SetTrue)
                .conflicts_with_all([options::JSON, options::PAIRS, options::SUMMARY]),
        )
        .arg(
            Arg::new(options::SPLIT)
                .short('S')
                .long("split")
                .help("split ranges by specified columns")
                .conflicts_with(options::ALL)
                .action(ArgAction::Set)
                .value_name("list"),
        )
        .arg(
            Arg::new(options::SYSROOT)
                .short('s')
                .long("sysroot")
                .help("use the specified directory as system root")
                .action(ArgAction::Set)
                .value_name("dir"),
        )
        .arg(
            Arg::new(options::SUMMARY)
                .long("summary")
                .help("print summary information")
                .ignore_case(true)
                .action(ArgAction::Set)
                .value_name("when")
                .value_delimiter(',')
                .value_parser(EnumValueParser::<Summary>::new())
                .conflicts_with_all([options::RAW, options::PAIRS, options::JSON])
                .num_args(0..=1)
                .default_missing_value("only"),
        )
        .after_help(format!(
            "Available output columns:\n{}",
            Column::value_variants()
                .iter()
                .map(|col| format!("{:>11}  {}", col.get_name(), col.get_help()))
                .collect::<Vec<_>>()
                .join("\n")
        ))
}
