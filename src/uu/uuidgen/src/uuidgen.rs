// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

#[cfg(target_os = "windows")]
use windows::Win32::{
    Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_SUCCESS},
    NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
        GAA_FLAG_SKIP_FRIENDLY_NAME, GAA_FLAG_SKIP_MULTICAST, GAA_FLAG_SKIP_UNICAST,
        IP_ADAPTER_ADDRESSES_LH,
    },
    Networking::WinSock::AF_UNSPEC,
};

use clap::{crate_version, Arg, ArgAction, Command};

#[cfg(all(target_family = "unix", not(target_os = "redox")))]
use nix::ifaddrs::getifaddrs;
use thiserror::Error;
use uucore::{
    error::{UError, UResult},
    format_usage,
};
use uuid::Uuid;

const ABOUT: &str = "\
Create UUIDs:
 - v1: time + MAC address (-t/--time)
 - v3: namespace + name, MD5 based (-m/--md5)
 - v4: random (-r/--random)
 - v5: namespace + name, SHA1 based (-s/--sha1)";
const USAGE: &str = "{} [options]";

#[derive(Debug, Error)]
enum UuidgenError {
    #[error("--name requires --namespace argument")]
    NameWithoutNamespace,
    #[error("--namespace requires --name argument")]
    NamespaceWithoutName,
    #[error("--namespace requires --md5 or --sha1")]
    NamespaceWithoutHash,
    #[error("--md5 or --sha1 requires --namespace argument")]
    HashWithoutNamespace,
    #[error("not a valid hex string")]
    InvalidHex,
    #[error("unknown namespace alias: '{0}'")]
    UnknownAlias(String),
    #[error("invalid uuid for namespace: '{0}'")]
    InvalidNamespace(String),
}

impl UError for UuidgenError {
    // like the reference, every one of these errors points to --help
    fn usage(&self) -> bool {
        true
    }
}

#[uucore::main]
pub fn uumain(args: impl uucore::Args) -> UResult<()> {
    let args = uu_app().try_get_matches_from_mut(args)?;

    let md5 = args.get_flag(options::MD5);
    let sha1 = args.get_flag(options::SHA1);

    let namespace = args.get_one::<String>(options::NAMESPACE);
    let name: Option<&String> = args.get_one(options::NAME);

    // the same checks, in the same order, as the reference
    if name.is_some() && namespace.is_none() {
        return Err(UuidgenError::NameWithoutNamespace.into());
    }
    if namespace.is_some() && name.is_none() {
        return Err(UuidgenError::NamespaceWithoutName.into());
    }
    if namespace.is_some() && !(md5 || sha1) {
        return Err(UuidgenError::NamespaceWithoutHash.into());
    }
    if (md5 || sha1) && namespace.is_none() {
        return Err(UuidgenError::HashWithoutNamespace.into());
    }

    if args.get_flag(options::TIME) {
        let node_id = get_node_id().unwrap_or_else(|| {
            let mut default: [u8; 6] = rand::random();
            default[0] |= 0x01;
            default
        });
        println!("{:?}", Uuid::now_v1(&node_id));
    } else if md5 || sha1 {
        let f = if md5 { Uuid::new_v3 } else { Uuid::new_v5 };
        let name = name.expect("name to be set");
        // the hex name is decoded before the namespace is parsed
        let name = if args.get_flag(options::HEX) {
            decode_hex(name).ok_or(UuidgenError::InvalidHex)?
        } else {
            name.as_bytes().to_vec()
        };

        let namespace = namespace_from_str(namespace.expect("namespace to be set"))?;
        println!("{:?}", f(&namespace, &name));
    } else {
        // Random is the default
        println!("{}", Uuid::new_v4());
    }

    Ok(())
}

/// The name given with --hex: pairs of hexadecimal digits, nothing else.
fn decode_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}

pub fn uu_app() -> Command {
    let all_uuid_types = [options::RANDOM, options::TIME, options::MD5, options::SHA1];

    Command::new(uucore::util_name())
        .version(crate_version!())
        .about(ABOUT)
        .override_usage(format_usage(USAGE))
        .infer_long_args(true)
        .arg(
            Arg::new(options::RANDOM)
                .short('r')
                .long(options::RANDOM)
                .action(ArgAction::SetTrue)
                .overrides_with_all(all_uuid_types)
                .help("generate random UUID (v4)"),
        )
        .arg(
            Arg::new(options::TIME)
                .short('t')
                .long(options::TIME)
                .action(ArgAction::SetTrue)
                .overrides_with_all(all_uuid_types)
                .help("generate time UUID (v1)"),
        )
        .arg(
            Arg::new(options::NAMESPACE)
                .short('n')
                .long(options::NAMESPACE)
                .action(ArgAction::Set)
                .allow_hyphen_values(true)
                .overrides_with(options::NAMESPACE)
                .help("namespace for md5/sha1 - a UUID or one of: @dns @url @oid @x500"),
        )
        .arg(
            Arg::new(options::NAME)
                .short('N')
                .long(options::NAME)
                .action(ArgAction::Set)
                .allow_hyphen_values(true)
                .overrides_with(options::NAME)
                .help("name for md5/sha1"),
        )
        .arg(
            Arg::new(options::MD5)
                .short('m')
                .long(options::MD5)
                .action(ArgAction::SetTrue)
                .overrides_with_all(all_uuid_types)
                .help("generate md5 UUID (v3)"),
        )
        .arg(
            Arg::new(options::SHA1)
                .short('s')
                .long(options::SHA1)
                .action(ArgAction::SetTrue)
                .overrides_with_all(all_uuid_types)
                .help("generate sha1 UUID (v5)"),
        )
        .arg(
            // the reference ignores operands
            Arg::new("operands")
                .num_args(0..)
                .hide(true)
                .action(ArgAction::Append),
        )
        .arg(
            Arg::new(options::HEX)
                .short('x')
                .long(options::HEX)
                .action(ArgAction::SetTrue)
                .overrides_with(options::HEX)
                .help("interpret name as a hex string"),
        )
}

fn namespace_from_str(s: &str) -> Result<Uuid, UuidgenError> {
    match s {
        "@dns" => Ok(Uuid::NAMESPACE_DNS),
        "@url" => Ok(Uuid::NAMESPACE_URL),
        "@oid" => Ok(Uuid::NAMESPACE_OID),
        "@x500" => Ok(Uuid::NAMESPACE_X500),
        _ if s.starts_with('@') => Err(UuidgenError::UnknownAlias(s.to_string())),
        // only the 36-character hyphenated form, like libuuid's uuid_parse()
        _ => match Uuid::try_parse(s) {
            Ok(uuid) if s.len() == 36 => Ok(uuid),
            _ => Err(UuidgenError::InvalidNamespace(s.to_string())),
        },
    }
}

mod options {
    pub const RANDOM: &str = "random";
    pub const TIME: &str = "time";
    pub const MD5: &str = "md5";
    pub const SHA1: &str = "sha1";
    pub const NAMESPACE: &str = "namespace";
    pub const NAME: &str = "name";
    pub const HEX: &str = "hex";
}

#[cfg(target_os = "windows")]
fn get_node_id() -> Option<[u8; 6]> {
    unsafe {
        // Skip everything we can - we are only interested in PhysicalAddress
        let flags = GAA_FLAG_SKIP_UNICAST
            | GAA_FLAG_SKIP_ANYCAST
            | GAA_FLAG_SKIP_MULTICAST
            | GAA_FLAG_SKIP_DNS_SERVER
            | GAA_FLAG_SKIP_FRIENDLY_NAME;

        let mut size = 0;
        let ret = GetAdaptersAddresses(AF_UNSPEC.0 as u32, flags, None, None, &mut size);
        if ret != ERROR_BUFFER_OVERFLOW.0 {
            return None;
        }

        let mut buf = vec![0u8; size as usize];
        let ret = GetAdaptersAddresses(
            AF_UNSPEC.0 as u32,
            flags,
            None,
            Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
            &mut size,
        );
        if ret != ERROR_SUCCESS.0 {
            return None;
        }

        // SAFETY: GetAdaptersAddresses returns ERROR_NO_DATA error if it's zero len
        let mut adapter_ptr = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !adapter_ptr.is_null() {
            let adapter = adapter_ptr.read();

            if adapter.PhysicalAddressLength == 6 {
                return Some(adapter.PhysicalAddress[0..6].try_into().unwrap());
            }

            adapter_ptr = adapter.Next;
        }
    }
    None
}

#[cfg(all(target_family = "unix", not(target_os = "redox")))]
fn get_node_id() -> Option<[u8; 6]> {
    getifaddrs().ok().and_then(|iflist| {
        iflist
            .filter_map(|intf| intf.address?.as_link_addr()?.addr())
            .find(|mac| mac.iter().any(|x| *x != 0))
    })
}

#[cfg(not(any(
    target_os = "windows",
    all(target_family = "unix", not(target_os = "redox"))
)))]
fn get_node_id() -> Option<[u8; 6]> {
    None
}
