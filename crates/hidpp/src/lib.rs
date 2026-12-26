//! Hardware-safe HID++ 2.0 protocol engine, codecs, device catalog, and mock transport.

pub mod codec;
pub mod device_catalog;
pub mod device_session;
pub mod feature_entry;
pub mod feature_id;
pub mod feature_safety;
pub mod feature_table;
pub mod hid_transport;
pub mod mock_transport;
pub mod packet;
pub mod protocol_version;
pub mod report_id;

pub use device_catalog::DeviceCatalog;
pub use device_session::DeviceSession;
pub use feature_entry::FeatureEntry;
pub use feature_id::FeatureId;
pub use feature_safety::FeatureSafetyPolicy;
pub use feature_table::FeatureTable;
pub use hid_transport::HidTransport;
pub use mock_transport::{MockDeviceState, MockTransport};
pub use packet::HidppPacket;
pub use protocol_version::ProtocolVersion;
pub use report_id::ReportId;
