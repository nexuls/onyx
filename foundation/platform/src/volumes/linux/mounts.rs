//! Parses `/proc/self/mountinfo`, described in `proc_pid_mountinfo(5)`.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;

use onyx_core::{AbsPath, VolumeKind};

/// One line of the list.
#[derive(Debug)]
pub(super) struct Mount {
    pub(super) folder: AbsPath,
    /// The device, or whatever else the file system reads from.
    pub(super) source: Vec<u8>,
    format: Vec<u8>,
}

/// Lines that cannot be parsed are left out.
pub(super) fn parse_mounts(text: &[u8]) -> Vec<Mount> {
    text.split(|&byte| byte == b'\n')
        .filter_map(parse_mount)
        .collect()
}

/// `36 35 98:0 /root /mnt/folder rw,noatime master:1 - ext3 /dev/sda1 rw`
///
/// The number of fields before the dash varies.
fn parse_mount(line: &[u8]) -> Option<Mount> {
    let mut fields = line.split(|&byte| byte == b' ');
    let folder = unescape(fields.nth(4)?);
    fields.find(|&field| field == b"-")?;
    let format = fields.next()?.to_vec();
    let source = unescape(fields.next()?);
    Some(Mount {
        folder: AbsPath::parse(OsString::from_vec(folder)).ok()?,
        source,
        format,
    })
}

/// Spaces and other special characters are written as `\040`.
fn unescape(field: &[u8]) -> Vec<u8> {
    let mut plain = Vec::with_capacity(field.len());
    let mut rest = field;
    while let Some((&first, after)) = rest.split_first() {
        let code = after
            .get(..3)
            .filter(|_| first == b'\\')
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 8).ok());
        if let Some(code) = code {
            plain.push(code);
            rest = &after[3..];
        } else {
            plain.push(first);
            rest = after;
        }
    }
    plain
}

impl Mount {
    /// How the volume is attached, or `None` when nobody would look for it.
    pub(super) fn kind(&self) -> Option<VolumeKind> {
        const NETWORK: [&[u8]; 9] = [
            b"nfs",
            b"nfs4",
            b"cifs",
            b"smb3",
            b"9p",
            b"virtiofs",
            b"fuse.sshfs",
            b"fuse.rclone",
            b"fuse.davfs",
        ];
        // Parts of the system that are drives of their own on many computers.
        const HIDDEN: [&str; 8] = [
            "/boot", "/efi", "/etc", "/nix", "/snap", "/usr", "/var", "/run",
        ];
        let folder = self.folder.as_path();
        if folder.parent().is_none() {
            return Some(VolumeKind::System);
        }
        if NETWORK.contains(&self.format.as_slice()) {
            return Some(VolumeKind::Network);
        }
        // Where `UDisks2` mounts what the user plugs in. Mounts directly in
        // `/media` are usually written by hand for a built-in drive.
        let below_media = folder.strip_prefix("/media").ok();
        if folder.starts_with("/run/media")
            || below_media.is_some_and(|rest| rest.components().count() > 1)
        {
            return Some(VolumeKind::Removable);
        }
        let device = self.source.starts_with(b"/dev/") && !self.source.starts_with(b"/dev/loop");
        let hidden = HIDDEN.iter().any(|hidden| folder.starts_with(hidden));
        (device && !hidden).then_some(VolumeKind::Internal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaped_characters_are_restored() {
        assert_eq!(unescape(br"My\040Stick"), b"My Stick");
        assert_eq!(unescape(br"back\134slash"), br"back\slash");
        assert_eq!(unescape(br"end\04"), br"end\04");
    }

    #[test]
    fn broken_lines_are_left_out() {
        assert!(parse_mounts(b"\nnonsense\n1 2 3 4 /mnt rw ext4\n").is_empty());
    }
}
