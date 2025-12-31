use std::{collections::HashMap, net::UdpSocket, str::Bytes};

use bytes::{Buf, BytesMut};

use crate::sections::{
    AnswerSection, HeaderSection, LabelInformation, ResourceRecord, read_question,
};
mod sections;

fn main() {
    let udp_socket = UdpSocket::bind("127.0.0.1:2053").expect("Failed to bind to address");
    let mut input_buffer = BytesMut::zeroed(512);

    loop {
        match udp_socket.recv_from(&mut input_buffer) {
            Ok((size, source)) => {
                println!("Received {} bytes from {}", size, source);
                let mut label_lookup: HashMap<usize, Vec<LabelInformation>> = HashMap::new();

                let incoming_header_data = HeaderSection::decode(&mut input_buffer);
                let mut questions = Vec::new();

                let mut buffer_position = 12;
                for _ in 0..incoming_header_data.qdcount {
                    let q = read_question(&mut input_buffer, buffer_position, &mut label_lookup);

                    buffer_position = q.offset;
                    questions.push(q.question);
                }
                println!("parsed {} questions: {:?}", questions.len(), questions);

                let mut output_buffer = BytesMut::new();

                let mut header = HeaderSection::new();
                header.id = incoming_header_data.id;
                header.qr = 1;
                header.opcode = incoming_header_data.opcode;
                header.rd = incoming_header_data.rd;
                header.rcode = incoming_header_data.rcode;
                header.qdcount = incoming_header_data.qdcount;
                header.ancount = questions.len() as u16;

                header.encode(&mut output_buffer);

                for question in &questions {
                    question.encode(&mut output_buffer);
                }

                for question in &questions {
                    let answer_section = AnswerSection {
                        records: vec![ResourceRecord {
                            name: question
                                .labels
                                .iter()
                                .map(|label_info| {
                                    let label = label_info.label.clone();
                                    let offset = label_info.offset;

                                    LabelInformation { label, offset }
                                })
                                .collect(),
                            rtype: 1,
                            rclass: 1,
                            ttl: 3600,
                            rdata: vec![192, 168, 1, 1],
                            rlength: 4,
                        }],
                    };
                    answer_section.encode(&mut output_buffer);
                }

                udp_socket
                    .send_to(&output_buffer, source)
                    .expect("Failed to send response");
            }
            Err(e) => {
                eprintln!("Error receiving data: {}", e);
                break;
            }
        }
    }
}
