use crate::{ContentPart, Message, Str};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ChannelTarget {
    pub conversation_id: Str,
    pub thread_id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OutgoingMessage {
    pub content: *const ContentPart,
    pub content_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SendMessageRequest {
    pub target: ChannelTarget,
    pub message: OutgoingMessage,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SendMessageResponse {
    pub message_id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Sender {
    pub id: Str,
    pub display_name: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct IncomingMessage {
    pub channel_id: Str,
    pub conversation_id: Str,
    pub thread_id: Str,
    pub message_id: Str,
    pub sender: Sender,
    pub message: Message,
}
