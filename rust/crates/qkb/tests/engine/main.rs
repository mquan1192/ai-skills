//! The engine tests of 3.x, one module per Python file, plus the checks new in 4.0.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

#[allow(dead_code)]
mod support;

mod b0_cli_compat;
mod b0_migrate;
mod b0_project;
mod b0_resolver;
mod b1_chunks_formats;
mod b1_lowfixes;
mod b1_ops;
mod b1_query;
mod b1_retrieval;
mod b2_summary;
mod c_codelinks;
mod c_engine;
mod c_reports;
mod code_brief;
mod code_follow;
mod code_gaps;
mod code_index;
mod code_langs;
mod d_packs;
mod d_vn;
mod e2_model_trust;
mod e2_pack_trust;
mod e3_model_speed;
mod e3_usage_log;
mod e_vectors;
mod exports;
mod f_commands_doc;
mod f_confidence;
mod f_data_kept;
mod f_exit_codes;
mod f_gist;
mod f_hubs;
mod f_verify_warnings;
mod graph;
mod incremental;
mod interop;
mod markdown;
mod overview;
mod search;
mod sources;
mod security;
mod semantic;
mod semantic_model;
mod v4;
