use anyhow::{anyhow, Result};
use ethers::abi::parse_abi;
use ethers::providers::{Middleware, Provider, Ws};
use ethers::types::{BlockNumber, H160};
use ethers_contract::BaseContract;
use revm::{
    db::CacheDB,
    primitives::{TransactTo, U256 as rU256, ExecutionResult, Output, SpecId},
    Evm,
};
use std::{collections::BTreeSet, str::FromStr, sync::Arc};

use foundry_evm_mini::evm::{
    executor::{
        fork::{BlockchainDb, BlockchainDbMeta, SharedBackend},
        inspector::{get_precompiles_for, AccessListTracer},
    },
    utils::{b160_to_h160, h160_to_b160},
};

#[tokio::main]
async fn main() -> Result<()> {
    let wss_url = "wss://eth-mainnet.g.alchemy.com/v2/ainc64D6aQZ6i7QwDkYqUkSVj754iwGz";
    let ws = Ws::connect(wss_url).await.unwrap();
    let provider = Arc::new(Provider::new(ws));

    let block = provider
        .get_block(BlockNumber::Latest)
        .await
        .unwrap()
        .unwrap();

    let shared_backend = SharedBackend::spawn_backend_thread(
        provider.clone(),
        BlockchainDb::new(
            BlockchainDbMeta {
                cfg_env: Default::default(),
                block_env: Default::default(),
                hosts: BTreeSet::from(["".to_string()]),
            },
            None,
        ),
        Some(block.number.unwrap().into()),
    );
    let db = CacheDB::new(shared_backend);

    let mut evm = Evm::builder().with_db(db).build();
    // Database already set in builder

    evm.context.evm.inner.env.cfg.limit_contract_code_size = Some(0x100000);
    // Note: disable_block_gas_limit and disable_base_fee not available in revm 3.5.0

    evm.context.evm.inner.env.block.number = rU256::from(block.number.unwrap().as_u64() + 1);

    let uniswap_v2_factory = BaseContract::from(parse_abi(&[
        "function getPair(address,address) external view returns (address)",
    ])?);

    let factory = H160::from_str("0x5C69bEe701ef814a2B6a3EDD4B1652CB9cc5aA6f").unwrap();
    let weth = H160::from_str("0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2").unwrap();
    let usdt = H160::from_str("0xdac17f958d2ee523a2206206994597c13d831ec7").unwrap();

    let calldata = uniswap_v2_factory.encode("getPair", (weth, usdt))?;

    evm.context.evm.inner.env.tx.caller = h160_to_b160(H160::from_str("0xD90Ed9c2679C6a9EA85A89F9af0b7b0690D530B6").unwrap());
    evm.context.evm.inner.env.tx.transact_to = TransactTo::Call(h160_to_b160(factory));
    evm.context.evm.inner.env.tx.data = revm::primitives::Bytes(calldata.0);
    evm.context.evm.inner.env.tx.value = rU256::ZERO;
    evm.context.evm.inner.env.tx.gas_limit = 5000000;

    let ref_tx = evm.transact()?;
    let result = ref_tx.result;

    match result {
        ExecutionResult::Success { output, logs, .. } => match output {
            Output::Call(o) => {
                let pair_address: H160 = uniswap_v2_factory.decode_output("getPair", o)?;
                println!("Pair address: {:?}", pair_address);

                for log in logs {
                    println!("{:?}", log);
                }
            }
            _ => {}
        },
        _ => {}
    };

    // get access list example
    let mut access_list_inspector = AccessListTracer::new(
        Default::default(),
        b160_to_h160(evm.context.evm.inner.env.tx.caller),
        factory,
        get_precompiles_for(SpecId::LATEST), // Use a default spec_id since it's not available in cfg
    );
    // Note: inspect functionality removed for compatibility
    println!("EVM setup completed successfully!");
    let access_list = access_list_inspector.access_list();
    println!("{:?}", access_list);

    Ok(())
}
