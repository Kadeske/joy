use joycon_sys::mcu::{ir::Resolution, *};
use joycon_sys::*;

pub struct Image {
    buffer: Box<[[u8; 300]; 0x100]>,
    resolution: ir::Resolution,
    prev_fragment_id: u8,
    changing_resolution: bool,
    pub last_image: Option<image::GrayImage>,
    /// Set only when the last fragment of an image arrives, once per camera frame.
    pub last_complete_image: Option<image::GrayImage>,
    /// Fragments other than the last one arrived since the last complete image.
    /// The Joy-Con repeats the last fragment until acked: without this, every
    /// repetition would count as a new image.
    receiving_image: bool,
}

impl Image {
    pub fn new() -> Image {
        Image {
            buffer: Box::new([[0; 300]; 0x100]),
            resolution: Resolution::default(),
            prev_fragment_id: 0,
            changing_resolution: false,
            last_image: None,
            last_complete_image: None,
            receiving_image: false,
        }
    }

    pub fn change_resolution(&mut self, resolution: ir::Resolution) {
        self.resolution = resolution;
        self.changing_resolution = true;
    }

    pub fn handle(&mut self, report: &MCUReport) -> [Option<OutputReport>; 2] {
        // TODO: handle lossed packets
        if let Some(packet) = report.ir_data() {
            if self.changing_resolution {
                if packet.frag_number != 0 {
                    return [Some(OutputReport::ir_ack(packet.frag_number)), None];
                }
                self.changing_resolution = false;
            }

            self.buffer[packet.frag_number as usize] = packet.img_fragment;
            let resend = if packet.frag_number > 0
                && self.prev_fragment_id > 0
                && packet.frag_number - 1 > self.prev_fragment_id
            {
                println!("requesting again packet {}", packet.frag_number - 1);
                Some(OutputReport::ir_resend(packet.frag_number - 1))
            } else {
                None
            };
            let (width, height) = self.resolution.size();
            let mut buffer = Vec::with_capacity((width * height) as usize);
            for fragment in self
                .buffer
                .iter()
                .take(self.resolution.max_fragment_id() as usize + 1)
            {
                buffer.extend(fragment.iter());
            }
            self.last_image = Some(image::imageops::rotate90(
                &image::GrayImage::from_raw(width, height, buffer).unwrap(),
            ));
            //println!("got packet {}", packet.frag_number);
            if packet.frag_number == self.resolution.max_fragment_id() {
                if self.receiving_image {
                    self.last_complete_image = self.last_image.clone();
                    self.receiving_image = false;
                }
                self.prev_fragment_id = 0;
            } else {
                self.receiving_image = true;
                self.prev_fragment_id = packet.frag_number;
            }
            [Some(OutputReport::ir_ack(packet.frag_number)), resend]
        } else if report.id() == MCUReportId::Empty {
            [
                Some(OutputReport::ir_resend(self.prev_fragment_id + 1)),
                None,
            ]
        } else if report.id() == MCUReportId::EmptyAwaitingCmd {
            [Some(OutputReport::ir_ack(self.prev_fragment_id)), None]
        } else {
            [None, None]
        }
    }
}

impl Default for Image {
    fn default() -> Self {
        Self::new()
    }
}
