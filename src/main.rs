use std::{env, net::UdpSocket};

use bytes::BytesMut;

use crate::sections::{AnswerSection, DNSMessage, HeaderSection};
mod sections;

fn main() {
    let args: Vec<String> = env::args().collect();

    let forwarding_address: Option<String> = if args.contains(&"--resolver".to_string()) {
        let addr = args.get(2).unwrap().to_string();
        println!("Forwarding DNS requests to {}", &addr);
        Some(addr)
    } else {
        None
    };
    let udp_socket = UdpSocket::bind("127.0.0.1:2053").expect("Failed to bind to address");
    let mut input_buffer = BytesMut::zeroed(512);

    loop {
        match udp_socket.recv_from(&mut input_buffer) {
            Ok((size, source)) => {
                println!("Received {} bytes from {}", size, source);
                let original_packet = input_buffer[..size].to_vec();
                let mut message = DNSMessage::decode(&mut input_buffer);

                if let Some(faddress) = forwarding_address.as_ref() {
                    let mut all_answers: Vec<AnswerSection> = Vec::new();

                    // Send each question as a separate request
                    for (i, question) in message.questions.iter().enumerate() {
                        // Build a single-question DNS packet
                        let single_query = DNSMessage {
                            header: HeaderSection {
                                id: message.header.id + i as u16, // Unique ID for each
                                qr: 0,                            // This is a query
                                opcode: message.header.opcode,
                                aa: 0,
                                tc: 0,
                                rd: message.header.rd,
                                ra: 0,
                                z: 0,
                                rcode: 0,
                                qdcount: 1, // Only one question!
                                ancount: 0,
                                nscount: 0,
                                arcount: 0,
                            },
                            questions: vec![question.clone()],
                            answers: vec![],
                        };

                        // Encode and send
                        let query_packet = single_query.encode_query();
                        udp_socket
                            .send_to(&query_packet, faddress)
                            .expect("Failed to forward");

                        // Receive response
                        let mut response_buffer = BytesMut::zeroed(512);
                        let (recv_size, _) = udp_socket
                            .recv_from(&mut response_buffer)
                            .expect("Failed to receive");

                        println!(
                            "Received {} bytes from forwarder for question {}",
                            recv_size, i
                        );

                        // Decode and collect answers
                        let response = DNSMessage::decode(&mut response_buffer);
                        all_answers.extend(response.answers);
                    }

                    //  merged response
                    let mut final_response = DNSMessage {
                        header: HeaderSection {
                            id: message.header.id, // Original ID from tester
                            qr: 1,                 // This is a response
                            opcode: message.header.opcode,
                            aa: 0,
                            tc: 0,
                            rd: message.header.rd,
                            ra: 0,
                            z: 0,
                            rcode: 4,
                            qdcount: message.questions.len() as u16,
                            ancount: 0, // Will be set in encode
                            nscount: 0,
                            arcount: 0,
                        },
                        questions: message.questions.clone(),
                        answers: all_answers,
                    };

                    let response_buffer = final_response.encode(false);
                    udp_socket
                        .send_to(&response_buffer, source)
                        .expect("Failed to send response");
                } else {
                    let output_buffer = message.encode(true);
                    udp_socket
                        .send_to(&output_buffer, source)
                        .expect("Failed to send response");
                }
                input_buffer = BytesMut::zeroed(512);
            }
            Err(e) => {
                eprintln!("Error receiving data: {}", e);
                break;
            }
        }
    }
}
