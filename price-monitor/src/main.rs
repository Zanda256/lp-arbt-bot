#![deny(
    clippy::disallowed_methods,
    clippy::suspicious,
    clippy::style,
    clippy::clone_on_ref_ptr
)]
#![warn(clippy::pedantic)]
#![allow(clippy::module_name_repetitions)]

use clap::Parser;
use std::{path::PathBuf, str::FromStr};
use yellowstone_vixen::{
    self as vixen, Pipeline,
    filter_pipeline::FilterPipeline,
    vixen_core::{Prefilter, Pubkey},
};

use yellowstone_vixen_raydium_clmm_parser::{
    accounts_parser::AccountParser as RaydiumCLmmAccParser,
    instructions_parser::InstructionParser as RaydiumClmmIxParser,
};

use bytemuck::{Pod, Zeroable, from_bytes};
// use futures::stream::StreamExt;
// use solana_sdk::pubkey::Pubkey;
// use std::collections::HashMap;
// use std::str::FromStr;
use tokio::sync::mpsc::{Receiver, Sender};
// use yellowstone_grpc_client::GeyserGrpcClient;
// use yellowstone_grpc_proto::prelude::*;
use yellowstone_vixen_yellowstone_grpc_source::YellowstoneGrpcSource;

// Raydium CLMM Program ID (Mainnet)
const RAYDIUM_CLMM_PROGRAM_ID: &str = "CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK";

const WSOL_USDT_CLMM_POOL_STATE_ID: &str = "3nMFwZXwY1s1M5s8vYAHqd4wGs4iSxXE4LRoUMMYqEgF";

// // Your pool IDs
// const POOL_1_ID: &str = "YOUR_POOL_1_ADDRESS_HERE";
// const POOL_2_ID: &str = "YOUR_POOL_2_ADDRESS_HERE";

// // Number of rewards
// const REWARD_NUM: usize = 3;

// /// Raydium CLMM Pool State
// /// This matches the on-chain account layout exactly
// #[repr(C)]
// #[derive(Copy, Clone)] // Pod, Zeroable
// struct PoolState {
//     // Bump to identify PDA
//     pub bump: [u8; 1], // 1
//     // Which config the pool belongs to
//     pub amm_config: Pubkey, // 32
//     // Pool creator
//     pub owner: Pubkey, // 32

//     // Token pair of the pool, where token_mint_0 address < token_mint_1 address
//     pub token_mint_0: Pubkey, // 32
//     pub token_mint_1: Pubkey, // 32

//     // Token pair vault
//     pub token_vault_0: Pubkey, // 32
//     pub token_vault_1: Pubkey, // 32

//     // Observation account key
//     pub observation_key: Pubkey, // 32

//     // Mint decimals
//     pub mint_decimals_0: u8, // 1
//     pub mint_decimals_1: u8, // 1

//     // The minimum number of ticks between initialized ticks
//     pub tick_spacing: u16, // 2

//     // The currently in range liquidity available to the pool
//     pub liquidity: u128, // 16

//     // The current price of the pool as a sqrt(token_1/token_0) Q64.64 value
//     pub sqrt_price_x64: u128, // 16

//     // The current tick of the pool
//     pub tick_current: i32, // 4

//     pub padding3: u16, // 2
//     pub padding4: u16, // 2

//     // The fee growth as a Q64.64 number
//     pub fee_growth_global_0_x64: u128, // 16
//     pub fee_growth_global_1_x64: u128, // 16

//     // The amounts of token_0 and token_1 that are owed to the protocol
//     pub protocol_fees_token_0: u64, // 8
//     pub protocol_fees_token_1: u64, // 8

//     // The amounts in and out of swap token_0 and token_1
//     pub swap_in_amount_token_0: u128,  //  16
//     pub swap_out_amount_token_1: u128, //  16
//     pub swap_in_amount_token_1: u128,  //  16
//     pub swap_out_amount_token_0: u128, //  16

//     // Bitwise representation of the state of the pool
//     pub status: u8,       //  1
//     pub padding: [u8; 7], //  7

//     // Reward infos (3 rewards)
//     pub reward_infos: [RewardInfo; REWARD_NUM],

//     // Packed initialized tick array state
//     pub tick_array_bitmap: [u64; 16],

//     // Fee tracking
//     pub total_fees_token_0: u64,
//     pub total_fees_claimed_token_0: u64,
//     pub total_fees_token_1: u64,
//     pub total_fees_claimed_token_1: u64,

//     pub fund_fees_token_0: u64,
//     pub fund_fees_token_1: u64,

//     // The timestamp allowed for swap in the pool
//     pub open_time: u64,

//     // Account recent update epoch
//     pub recent_epoch: u64,

//     // Unused bytes for future upgrades
//     pub padding1: [u64; 24],
//     pub padding2: [u64; 32],
// }

// #[repr(C)]
// #[derive(Copy, Clone)] // Pod, Zeroable
// struct RewardInfo {
//     pub reward_state: u8,
//     pub open_time: u64,
//     pub end_time: u64,
//     pub last_update_time: u64,
//     pub emissions_per_second_x64: u128,
//     pub reward_total_emissioned: u64,
//     pub reward_claimed: u64,
//     pub token_mint: Pubkey,
//     pub token_vault: Pubkey,
//     pub authority: Pubkey,
//     pub reward_growth_global_x64: u128,
// }

// // Pool status bit indices
// #[allow(dead_code)]
// enum PoolStatusBitIndex {
//     OpenPositionOrIncreaseLiquidity = 0,
//     DecreaseLiquidity = 1,
//     CollectFee = 2,
//     CollectReward = 3,
//     Swap = 4,
// }

// impl PoolState {
//     const DISCRIMINATOR: [u8; 8] = [247, 237, 227, 245, 215, 195, 222, 70];

//     // /// Parse pool state from raw account data using zero-copy
//     // fn from_bytes(data: &[u8]) -> Result<&Self, Box<dyn std::error::Error>> {
//     //     // Check minimum length
//     //     if data.len() < 8 + std::mem::size_of::<PoolState>() {
//     //         return Err("Account data too short".into());
//     //     }

//     //     // Verify discriminator (first 8 bytes)
//     //     if &data[0..8] != Self::DISCRIMINATOR {
//     //         return Err("Invalid account discriminator".into());
//     //     }

//     //     // Zero-copy cast from bytes to struct (skip 8-byte discriminator)
//     //     let pool_state: &PoolState = from_bytes(&data[8..8 + std::mem::size_of::<PoolState>()]);

//     //     Ok(pool_state)
//     // }

//     /// Check if a specific status bit is enabled (normal operation)
//     fn is_status_enabled(&self, bit: PoolStatusBitIndex) -> bool {
//         let mask = 1u8 << (bit as u8);
//         self.status & mask == 0 // 0 = enabled, 1 = disabled
//     }
// }

#[derive(clap::Parser)]
#[command(version, author, about)]
pub struct Opts {
    #[arg(long, short)]
    config: PathBuf,
}

// /// Calculate price from sqrtPriceX64
// /// Price = (sqrtPriceX64 / 2^64)^2
// fn sqrt_price_x64_to_price(sqrt_price_x64: u128) -> f64 {
//     let q64 = 2u128.pow(64) as f64;
//     let sqrt_price = sqrt_price_x64 as f64 / q64;
//     sqrt_price * sqrt_price
// }

// /// Calculate price from tick index
// /// Price = 1.0001^tick
// fn tick_to_price(tick: i32) -> f64 {
//     1.0001_f64.powi(tick)
// }

// /// Format large numbers with commas
// fn format_number(n: u128) -> String {
//     let s = n.to_string();
//     let mut result = String::new();
//     for (i, c) in s.chars().rev().enumerate() {
//         if i > 0 && i % 3 == 0 {
//             result.push(',');
//         }
//         result.push(c);
//     }
//     result.chars().rev().collect()
// }

#[derive(Debug)]
pub struct EventManager; //{
// mint_a_chan: Sender,
// mint_b_chan: Reciever,
//};

impl<V: std::fmt::Debug + Sync> vixen::Handler<V> for EventManager {
    async fn handle(&self, value: &V) -> vixen::HandlerResult<()> {
        println!("Handler called.");
        println!("Send to concurrent channel : {:?}", value);
        Ok(())
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Opts { config } = Opts::parse();
    let config = std::fs::read_to_string(config).expect("Error reading config file");
    let config = toml::from_str(&config).expect("Error parsing config");

    println!("Loaded config from file \n{:?}", config);

    let ray_clmm_task = vixen::Runtime::<YellowstoneGrpcSource>::builder()
        .account(Pipeline::new(
            RaydiumCLmmAccParser,
            [EventManager], // Prefilter::builder()
                            //     .transaction_accounts([Pubkey::from_str(WSOL_USDT_CLMM_POOL_STATE_ID).unwrap()]),
        ))
        .instruction(Pipeline::new(RaydiumClmmIxParser, [EventManager]))
        //.account(Pipeline::new(RaydiumCLmmAccParser, [EventManager]))
        // .instruction(Pipeline::new(
        //     yellowstone_vixen_meteora_amm_parser::instructions_parser::InstructionParser,
        //     [EventManager],
        // ))
        // .instruction(FilterPipeline::new(
        //     RaydiumClmmIxParser,
        //     [EventManager],
        //     Prefilter::builder()
        //         .transaction_accounts_include([
        //             Pubkey::from_str("GH8Ers4yzKR3UKDvgVu8cqJfGzU4cU62mTeg9bcJ7ug6").unwrap(),
        //             Pubkey::from_str("4xxM4cdb6MEsCxM52xvYqkNbzvdeWWsPDZrBcTqVGUar").unwrap(),
        //         ])
        //         .transaction_accounts([Pubkey::from_str(
        //             "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA",
        //         )
        //         .unwrap()]),
        // ))
        .try_build(config)?;

    println!("Successfully built vixen runtime");
    ray_clmm_task.try_run_async().await?;

    println!("Finished streaming events");

    Ok(())
}

// To use yellowstone grpc client directly
// Yellowstone endpoint configuration
// let endpoint = "your-grpc-endpoint:10000"; // e.g., "grpc.triton.one:10000"
// let token = Some("your-auth-token".to_string()); // Optional

// println!("🔌 Connecting to Yellowstone gRPC...");

// let mut client = GeyserGrpcClient::connect(endpoint, token, None)?;

// println!("✅ Connected to Yellowstone");

// // Parse pool addresses
// let pool_1 = Pubkey::from_str(POOL_1_ID)?;
// let pool_2 = Pubkey::from_str(POOL_2_ID)?;
// let program_id = Pubkey::from_str(RAYDIUM_CLMM_PROGRAM_ID)?;

// println!("📊 Monitoring Raydium CLMM pools:");
// println!("   Pool 1: {}", POOL_1_ID);
// println!("   Pool 2: {}", POOL_2_ID);
// println!("   Program: {}", RAYDIUM_CLMM_PROGRAM_ID);
// println!("\n⏳ Waiting for updates...\n");

// // Create subscription request
// let mut accounts = HashMap::new();
// accounts.insert(
//     "clmm_pools".to_string(),
//     SubscribeRequestFilterAccounts {
//         account: vec![pool_1.to_string(), pool_2.to_string()],
//         owner: vec![program_id.to_string()],
//         filters: vec![],
//     },
// );

// let mut subscribe_request = HashMap::new();
// subscribe_request.insert("client".to_string(), SubscribeRequest {
//     accounts,
//     slots: HashMap::new(),
//     transactions: HashMap::new(),
//     transactions_status: HashMap::new(),
//     blocks: HashMap::new(),
//     blocks_meta: HashMap::new(),
//     entry: HashMap::new(),
//     commitment: Some(CommitmentLevel::Confirmed as i32),
//     accounts_data_slice: vec![],
//     ping: None,
// });

// // Subscribe and get stream
// let (mut subscribe_tx, mut stream) = client.subscribe().await?;
// subscribe_tx.send(subscribe_request).await?;

// // Store latest prices for comparison
// let mut pool_prices: HashMap<String, f64> = HashMap::new();
// let mut update_count: HashMap<String, u64> = HashMap::new();

// // Process updates
// while let Some(message) = stream.next().await {
//     match message {
//         Ok(msg) => {
//             if let Some(update) = msg.update_oneof {
//                 match update {
//                     UpdateOneof::Account(account_update) => {
//                         if let Some(account_info) = account_update.account {
//                             let pool_address = bs58::encode(&account_info.pubkey).into_string();

//                             // Zero-copy parse the pool state
//                             match PoolState::from_bytes(&account_info.data) {
//                                 Ok(pool_state) => {
//                                     // Calculate prices
//                                     let price_from_sqrt = sqrt_price_x64_to_price(pool_state.sqrt_price_x64);
//                                     let price_from_tick = tick_to_price(pool_state.tick_current);

//                                     // Track update count
//                                     let count = update_count.entry(pool_address.clone()).or_insert(0);
//                                     *count += 1;

//                                     println!("\n╔══════════════════════════════════════════════════════════════╗");
//                                     println!("║ 🔄 Pool Update #{:<45} ║", count);
//                                     println!("╚══════════════════════════════════════════════════════════════╝");
//                                     println!("📍 Pool Address: {}", pool_address);
//                                     println!("🏦 Slot: {}", account_update.slot);
//                                     println!();

//                                     // Token pair info
//                                     println!("💱 Token Pair:");
//                                     println!("   Token 0: {} (decimals: {})",
//                                         pool_state.token_mint_0,
//                                         pool_state.mint_decimals_0
//                                     );
//                                     println!("   Token 1: {} (decimals: {})",
//                                         pool_state.token_mint_1,
//                                         pool_state.mint_decimals_1
//                                     );
//                                     println!();

//                                     // Price info
//                                     println!("💰 Price Information:");
//                                     println!("   Current Tick: {}", pool_state.tick_current);
//                                     println!("   Tick Spacing: {}", pool_state.tick_spacing);
//                                     println!("   Price (from √P): {:.10}", price_from_sqrt);
//                                     println!("   Price (from tick): {:.10}", price_from_tick);
//                                     println!("   √P (raw): {}", format_number(pool_state.sqrt_price_x64));
//                                     println!();

//                                     // Liquidity info
//                                     println!("💧 Liquidity:");
//                                     println!("   Current L: {}", format_number(pool_state.liquidity));
//                                     println!();

//                                     // Fee info
//                                     println!("💸 Fees:");
//                                     println!("   Protocol Fees Token 0: {}", pool_state.protocol_fees_token_0);
//                                     println!("   Protocol Fees Token 1: {}", pool_state.protocol_fees_token_1);
//                                     println!("   Total Fees Token 0: {}", pool_state.total_fees_token_0);
//                                     println!("   Total Fees Token 1: {}", pool_state.total_fees_token_1);
//                                     println!();

//                                     // Swap volume
//                                     println!("📊 Swap Volume:");
//                                     println!("   Token 0 In:  {}", format_number(pool_state.swap_in_amount_token_0));
//                                     println!("   Token 1 Out: {}", format_number(pool_state.swap_out_amount_token_1));
//                                     println!("   Token 1 In:  {}", format_number(pool_state.swap_in_amount_token_1));
//                                     println!("   Token 0 Out: {}", format_number(pool_state.swap_out_amount_token_0));
//                                     println!();

//                                     // Pool status
//                                     println!("🚦 Pool Status (0x{:02x}):", pool_state.status);
//                                     println!("   Can Open Position: {}",
//                                         if pool_state.is_status_enabled(PoolStatusBitIndex::OpenPositionOrIncreaseLiquidity) { "✅" } else { "❌" }
//                                     );
//                                     println!("   Can Decrease Liquidity: {}",
//                                         if pool_state.is_status_enabled(PoolStatusBitIndex::DecreaseLiquidity) { "✅" } else { "❌" }
//                                     );
//                                     println!("   Can Swap: {}",
//                                         if pool_state.is_status_enabled(PoolStatusBitIndex::Swap) { "✅" } else { "❌" }
//                                     );
//                                     println!();

//                                     // Reward info
//                                     println!("🎁 Rewards:");
//                                     for (i, reward) in pool_state.reward_infos.iter().enumerate() {
//                                         if reward.token_mint != Pubkey::default() {
//                                             println!("   Reward {}: {}", i, reward.token_mint);
//                                             println!("      Emissions/sec: {}", format_number(reward.emissions_per_second_x64));
//                                             println!("      Total Emitted: {}", reward.reward_total_emissioned);
//                                             println!("      Total Claimed: {}", reward.reward_claimed);
//                                         }
//                                     }
//                                     println!();

//                                     // Store price for comparison
//                                     pool_prices.insert(pool_address.clone(), price_from_sqrt);

//                                     // Compare prices if both pools have updated
//                                     if pool_prices.len() == 2 {
//                                         let prices: Vec<f64> = pool_prices.values().copied().collect();
//                                         let price_diff = (prices[0] - prices[1]).abs();
//                                         let diff_percent = (price_diff / prices[0].max(prices[1])) * 100.0;

//                                         println!("═══════════════════════════════════════════════════════════════");
//                                         println!("💰 CROSS-POOL ANALYSIS:");
//                                         println!("   Pool 1 Price: {:.10}", prices[0]);
//                                         println!("   Pool 2 Price: {:.10}", prices[1]);
//                                         println!("   Difference: {:.4}%", diff_percent);

//                                         if diff_percent > 0.5 {
//                                             println!("   ⚠️  ARBITRAGE OPPORTUNITY DETECTED!");
//                                         } else {
//                                             println!("   ✅ Prices in sync");
//                                         }
//                                         println!("═══════════════════════════════════════════════════════════════");
//                                     }

//                                     println!();
//                                 }
//                                 Err(e) => {
//                                     eprintln!("❌ Error parsing pool data: {}", e);
//                                     eprintln!("   Pool: {}", pool_address);
//                                     eprintln!("   Data length: {} bytes", account_info.data.len());
//                                 }
//                             }
//                         }
//                     }
//                     UpdateOneof::Ping(_) => {
//                         // Heartbeat - connection is alive
//                         print!(".");
//                         std::io::Write::flush(&mut std::io::stdout()).ok();
//                     }
//                     _ => {}
//                 }
//             }
//         }
//         Err(e) => {
//             eprintln!("\n❌ Stream error: {}", e);
//             eprintln!("Attempting to reconnect...");
//             break;
//         }
//     }
// }
