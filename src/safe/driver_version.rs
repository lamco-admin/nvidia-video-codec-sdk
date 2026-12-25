//! Speaking the API version of the installed driver.
//!
//! A driver takes calls made for its own version of the API and for older ones,
//! and refuses newer ones. Each call names the version in a word in every
//! structure. The bindings are those of 13.1, whose structures have not changed
//! since 12.2, so the version word alone decides which driver takes them. 12.1
//! has other structure numbers, and three structures end 8 reserved bytes later
//! there; [`Tailed`] holds those bytes. The fields this crate sets or reads are
//! at the same offsets in all of them, but for `meHintCountsPerBlock` and
//! `meExternalHints` in [`NV_ENC_PIC_PARAMS`] and the flags of
//! [`NV_ENC_RECONFIGURE_PARAMS`], which stay zero.

use crate::sys::nvEncodeAPI::{
    NVENCAPI_VERSION,
    NV_ENCODE_API_FUNCTION_LIST,
    NV_ENCODE_API_FUNCTION_LIST_VER,
    NV_ENC_CONFIG,
    NV_ENC_CONFIG_VER,
    NV_ENC_CREATE_BITSTREAM_BUFFER,
    NV_ENC_CREATE_BITSTREAM_BUFFER_VER,
    NV_ENC_CREATE_INPUT_BUFFER,
    NV_ENC_CREATE_INPUT_BUFFER_VER,
    NV_ENC_INITIALIZE_PARAMS,
    NV_ENC_INITIALIZE_PARAMS_VER,
    NV_ENC_LOCK_BITSTREAM,
    NV_ENC_LOCK_BITSTREAM_VER,
    NV_ENC_LOCK_INPUT_BUFFER,
    NV_ENC_LOCK_INPUT_BUFFER_VER,
    NV_ENC_MAP_INPUT_RESOURCE,
    NV_ENC_MAP_INPUT_RESOURCE_VER,
    NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS,
    NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS_VER,
    NV_ENC_PIC_PARAMS,
    NV_ENC_PIC_PARAMS_VER,
    NV_ENC_PRESET_CONFIG,
    NV_ENC_PRESET_CONFIG_VER,
    NV_ENC_RECONFIGURE_PARAMS,
    NV_ENC_RECONFIGURE_PARAMS_VER,
    NV_ENC_REGISTER_RESOURCE,
    NV_ENC_REGISTER_RESOURCE_VER,
};

/// The versions the bindings can speak, newest first.
const SPOKEN: [(u32, u32); 4] = [(13, 1), (13, 0), (12, 2), (12, 1)];

/// A version of the encode API, as major and minor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApiVersion {
    major: u32,
    minor: u32,
}

impl ApiVersion {
    /// The newest version both the bindings and a driver speak, from what the
    /// driver reports as its newest. `None` for a driver older than 12.1 (530
    /// on Linux).
    pub(crate) fn for_driver(max_supported_version: u32) -> Option<Self> {
        let driver = (max_supported_version >> 4, max_supported_version & 0xf);
        SPOKEN
            .into_iter()
            .find(|&spoken| spoken <= driver)
            .map(|(major, minor)| Self { major, minor })
    }

    /// The major and the minor version.
    #[must_use]
    pub fn parts(self) -> (u32, u32) {
        (self.major, self.minor)
    }

    /// The version as `apiVersion` and every structure's version word carry it.
    pub(crate) fn word(self) -> u32 {
        self.major | (self.minor << 24)
    }

    /// Writes this version into a structure on its way to the driver.
    pub(crate) fn stamp<T: Versioned>(self, structure: &mut T) {
        let number = if (self.major, self.minor) == (12, 1) {
            T::NUMBER_IN_12_1
        } else {
            (T::VERSION >> 16) & 0xff
        };
        *structure.version() =
            (T::VERSION & !NVENCAPI_VERSION & !(0xff << 16)) | self.word() | (number << 16);
    }
}

/// A structure with a version word.
pub(crate) trait Versioned {
    /// The version word in the bindings' own version.
    const VERSION: u32;
    /// The structure's number in 12.1.
    const NUMBER_IN_12_1: u32;
    fn version(&mut self) -> &mut u32;
}

macro_rules! versioned {
    ($($structure:ty, $version:expr, $number_in_12_1:literal;)*) => {
        $(impl Versioned for $structure {
            const VERSION: u32 = $version;
            const NUMBER_IN_12_1: u32 = $number_in_12_1;
            fn version(&mut self) -> &mut u32 {
                &mut self.version
            }
        })*
    };
}

versioned! {
    NV_ENCODE_API_FUNCTION_LIST, NV_ENCODE_API_FUNCTION_LIST_VER, 2;
    NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS, NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS_VER, 1;
    NV_ENC_PRESET_CONFIG, NV_ENC_PRESET_CONFIG_VER, 4;
    NV_ENC_CONFIG, NV_ENC_CONFIG_VER, 8;
    NV_ENC_INITIALIZE_PARAMS, NV_ENC_INITIALIZE_PARAMS_VER, 6;
    NV_ENC_RECONFIGURE_PARAMS, NV_ENC_RECONFIGURE_PARAMS_VER, 1;
    NV_ENC_PIC_PARAMS, NV_ENC_PIC_PARAMS_VER, 6;
    NV_ENC_CREATE_INPUT_BUFFER, NV_ENC_CREATE_INPUT_BUFFER_VER, 1;
    NV_ENC_CREATE_BITSTREAM_BUFFER, NV_ENC_CREATE_BITSTREAM_BUFFER_VER, 1;
    NV_ENC_REGISTER_RESOURCE, NV_ENC_REGISTER_RESOURCE_VER, 4;
    NV_ENC_MAP_INPUT_RESOURCE, NV_ENC_MAP_INPUT_RESOURCE_VER, 4;
    NV_ENC_LOCK_INPUT_BUFFER, NV_ENC_LOCK_INPUT_BUFFER_VER, 1;
    NV_ENC_LOCK_BITSTREAM, NV_ENC_LOCK_BITSTREAM_VER, 1;
}

/// A structure followed by the reserved bytes 12.1 has at its end, so that such
/// a driver stays within it.
#[repr(C)]
pub(crate) struct Tailed<T> {
    pub structure: T,
    tail: u64,
}

impl<T> Tailed<T> {
    pub(crate) fn new(structure: T) -> Self {
        Self { structure, tail: 0 }
    }

    /// Points at the structure, valid for the tail as well.
    pub(crate) fn as_mut_ptr(&mut self) -> *mut T {
        (self as *mut Self).cast()
    }
}

#[cfg(test)]
mod tests {
    use std::mem::size_of;

    use super::*;

    fn stamped<T: Versioned + Default>(driver: u32) -> u32 {
        let mut structure = T::default();
        ApiVersion::for_driver(driver)
            .expect("a version both speak")
            .stamp(&mut structure);
        *structure.version()
    }

    // oracle: the words the C headers of nv-codec-headers n12.1.14.1,
    // n12.2.72.0 and n13.1.15.0 compile to
    #[test]
    fn each_driver_gets_its_own_version_word() {
        assert_eq!(stamped::<NV_ENC_CONFIG>(0xc1), 0xf108_000c);
        assert_eq!(stamped::<NV_ENC_CONFIG>(0xc2), 0xf209_000c);
        assert_eq!(stamped::<NV_ENC_CONFIG>(0xd0), 0xf009_000d);
        assert_eq!(stamped::<NV_ENC_CONFIG>(0xd1), 0xf109_000d);
        assert_eq!(stamped::<NV_ENC_LOCK_BITSTREAM>(0xc1), 0xf101_000c);
        assert_eq!(stamped::<NV_ENC_LOCK_BITSTREAM>(0xd1), 0xf102_000d);
        assert_eq!(stamped::<NV_ENC_MAP_INPUT_RESOURCE>(0xc1), 0x7104_000c);
        assert_eq!(stamped::<NV_ENC_MAP_INPUT_RESOURCE>(0xc2), 0x7204_000c);
        assert_eq!(stamped::<NV_ENCODE_API_FUNCTION_LIST>(0xc1), 0x7102_000c);
    }

    #[test]
    fn a_newer_driver_gets_the_newest_spoken_and_an_older_one_none() {
        let spoken = |driver| ApiVersion::for_driver(driver).map(ApiVersion::parts);
        assert_eq!(spoken(0xe0), Some((13, 1)));
        assert_eq!(spoken(0xd1), Some((13, 1)));
        assert_eq!(spoken(0xc3), Some((12, 2)));
        assert_eq!(spoken(0xc0), None);
        assert_eq!(spoken(0xb1), None);
    }

    #[test]
    fn a_stamp_replaces_an_earlier_one() {
        let mut config = NV_ENC_CONFIG::default();
        for driver in [0xd1, 0xc1, 0xc2] {
            let version = ApiVersion::for_driver(driver).expect("a version both speak");
            version.stamp(&mut config);
            assert_eq!(config.version, stamped::<NV_ENC_CONFIG>(driver));
        }
    }

    // oracle: sizeof in the C headers of 12.1, which are 8 bytes more than
    // those of 12.2 and later
    #[test]
    fn a_tailed_structure_is_as_long_as_12_1_has_it() {
        assert_eq!(size_of::<Tailed<NV_ENC_INITIALIZE_PARAMS>>(), 1808);
        assert_eq!(size_of::<Tailed<NV_ENC_RECONFIGURE_PARAMS>>(), 1824);
        assert_eq!(size_of::<Tailed<NV_ENC_LOCK_BITSTREAM>>(), 1552);
        assert_eq!(size_of::<NV_ENC_CONFIG>(), 3584);
        assert_eq!(size_of::<NV_ENC_PIC_PARAMS>(), 3360);
    }
}
