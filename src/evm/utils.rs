use ethers::{
    abi::{Abi, FixedBytes, Function},
    solc::EvmVersion,
    types::{Block, Chain, H256, U256},
};
use eyre::ContextCompat;
use revm::{
    interpreter::{opcode, InstructionResult},
    primitives::{ExecutionResult, HaltReason, SpecId, Env},
};
use std::collections::BTreeMap;

/// Small helper function to convert [U256] into [H256].
#[inline]
pub fn u256_to_h256_le(u: U256) -> H256 {
    let mut h = H256::default();
    u.to_little_endian(h.as_mut());
    h
}

/// Small helper function to convert [U256] into [H256].
#[inline]
pub fn u256_to_h256_be(u: U256) -> H256 {
    let mut h = H256::default();
    u.to_big_endian(h.as_mut());
    h
}

/// Small helper function to convert [H256] into [U256].
#[inline]
pub fn h256_to_u256_be(storage: H256) -> U256 {
    U256::from_big_endian(storage.as_bytes())
}

/// Small helper function to convert [H256] into [U256].
#[inline]
pub fn h256_to_u256_le(storage: H256) -> U256 {
    U256::from_little_endian(storage.as_bytes())
}

/// Small helper function to convert revm's [B160] into ethers's [H160].
#[inline]
pub fn b160_to_h160(b: revm::primitives::Address) -> ethers::types::H160 {
    ethers::types::H160(*b.0)
}

/// Small helper function to convert ethers's [H160] into revm's [B160].
#[inline]
pub fn h160_to_b160(h: ethers::types::H160) -> revm::primitives::Address {
    revm::primitives::Address::from(h.0)
}

/// Small helper function to convert revm's [B256] into ethers's [H256].
#[inline]
pub fn b256_to_h256(b: revm::primitives::B256) -> ethers::types::H256 {
    ethers::types::H256(b.0)
}

/// Small helper function to convert ether's [H256] into revm's [B256].
#[inline]
pub fn h256_to_b256(h: ethers::types::H256) -> revm::primitives::B256 {
    revm::primitives::B256::from(h.0)
}

/// Small helper function to convert ether's [U256] into revm's [U256].
#[inline]
pub fn u256_to_ru256(u: ethers::types::U256) -> revm::primitives::U256 {
    let mut buffer = [0u8; 32];
    u.to_little_endian(buffer.as_mut_slice());
    revm::primitives::U256::from_le_bytes(buffer)
}

/// Small helper function to convert revm's [U256] into ethers's [U256].
#[inline]
pub fn ru256_to_u256(u: revm::primitives::U256) -> ethers::types::U256 {
    ethers::types::U256::from_little_endian(&u.as_le_bytes())
}

/// Convert H256 to revm B256
#[inline]  
pub fn h256_to_revm_b256(h: ethers::types::H256) -> revm::primitives::B256 {
    revm::primitives::B256::from(h.0)
}

/// Convert revm B256 to H256
#[inline]
pub fn revm_b256_to_h256(b: revm::primitives::B256) -> ethers::types::H256 {
    ethers::types::H256(b.0)
}

/// Small helper function to convert an ExecutionResult into an InstructionResult
#[inline]
pub fn eval_to_instruction_result(result: ExecutionResult) -> InstructionResult {
    match result {
        ExecutionResult::Success { .. } => InstructionResult::Return,
        ExecutionResult::Revert { .. } => InstructionResult::Revert,
        ExecutionResult::Halt { reason, .. } => halt_to_instruction_result(reason),
    }
}

/// Small helper function to convert a HaltReason into an InstructionResult
#[inline]
pub fn halt_to_instruction_result(halt: HaltReason) -> InstructionResult {
    match halt {
        HaltReason::OutOfGas(_) => InstructionResult::OutOfGas,
        HaltReason::OpcodeNotFound => InstructionResult::OpcodeNotFound,
        HaltReason::InvalidEFOpcode => InstructionResult::InvalidEFOpcode,
        HaltReason::InvalidJump => InstructionResult::InvalidJump,
        HaltReason::NotActivated => InstructionResult::NotActivated,
        HaltReason::StackOverflow => InstructionResult::StackOverflow,
        HaltReason::StackUnderflow => InstructionResult::StackUnderflow,
        HaltReason::OutOfOffset => InstructionResult::OutOfOffset,
        HaltReason::CreateCollision => InstructionResult::CreateCollision,
        HaltReason::PrecompileError => InstructionResult::PrecompileError,
        HaltReason::NonceOverflow => InstructionResult::NonceOverflow,
        HaltReason::CreateContractSizeLimit => InstructionResult::CreateContractSizeLimit,
        HaltReason::CreateContractStartingWithEF => InstructionResult::CreateContractStartingWithEF,
        HaltReason::CreateInitCodeSizeLimit => InstructionResult::CreateInitCodeSizeLimit,
        HaltReason::OverflowPayment => InstructionResult::OverflowPayment,
        HaltReason::StateChangeDuringStaticCall => InstructionResult::StateChangeDuringStaticCall,
        HaltReason::CallNotAllowedInsideStatic => InstructionResult::CallNotAllowedInsideStatic,
        HaltReason::OutOfFunds => InstructionResult::OutOfFunds,
        HaltReason::CallTooDeep => InstructionResult::CallTooDeep,
        HaltReason::EofAuxDataOverflow => InstructionResult::Return, // Map to generic success
        HaltReason::EofAuxDataTooSmall => InstructionResult::Return, // Map to generic success
        HaltReason::EOFFunctionStackOverflow => InstructionResult::StackOverflow,
    }
}

/// Converts an `EvmVersion` into a `SpecId`.
#[inline]
pub fn evm_spec(evm: EvmVersion) -> SpecId {
    match evm {
        EvmVersion::Homestead => SpecId::HOMESTEAD,
        EvmVersion::TangerineWhistle => SpecId::TANGERINE,
        EvmVersion::SpuriousDragon => SpecId::SPURIOUS_DRAGON,
        EvmVersion::Byzantium => SpecId::BYZANTIUM,
        EvmVersion::Constantinople => SpecId::CONSTANTINOPLE,
        EvmVersion::Petersburg => SpecId::PETERSBURG,
        EvmVersion::Istanbul => SpecId::ISTANBUL,
        EvmVersion::Berlin => SpecId::BERLIN,
        EvmVersion::London => SpecId::LONDON,
        EvmVersion::Paris => SpecId::MERGE,
        EvmVersion::Shanghai => SpecId::SHANGHAI,
    }
}

/// Depending on the configured chain id and block number this should apply any specific changes
///
/// This checks for:
///    - prevrandao mixhash after merge
pub fn apply_chain_and_block_specific_env_changes<T>(
    env: &mut Env,
    block: &Block<T>,
) {
    if let Ok(chain) = Chain::try_from(U256::from(env.cfg.chain_id)) {
        let block_number = block.number.unwrap_or_default();

        match chain {
            Chain::Mainnet => {
                // after merge difficulty is supplanted with prevrandao EIP-4399
                if block_number.as_u64() >= 15_537_351u64 {
                    env.block.difficulty = env.block.prevrandao.unwrap_or_default().into();
                }

                return;
            }
            Chain::Arbitrum
            | Chain::ArbitrumGoerli
            | Chain::ArbitrumNova
            | Chain::ArbitrumTestnet => {
                // on arbitrum `block.number` is the L1 block which is included in the
                // `l1BlockNumber` field
                if let Some(l1_block_number) = block.other.get("l1BlockNumber").cloned() {
                    if let Ok(l1_block_number) = serde_json::from_value::<U256>(l1_block_number) {
                        env.block.number = u256_to_ru256(l1_block_number);
                    }
                }
            }
            _ => {}
        }
    }

    // if difficulty is `0` we assume it's past merge
    if block.difficulty.is_zero() {
        env.block.difficulty = env.block.prevrandao.unwrap_or_default().into();
    }
}

/// A map of program counters to instruction counters.
pub type PCICMap = BTreeMap<usize, usize>;

/// Builds a mapping from program counters to instruction counters.
pub fn build_pc_ic_map(_spec: SpecId, code: &[u8]) -> PCICMap {
    let mut pc_ic_map: PCICMap = BTreeMap::new();

    let mut i = 0;
    let mut cumulative_push_size = 0;
    while i < code.len() {
        let op = code[i];
        pc_ic_map.insert(i, i - cumulative_push_size);
        if op >= opcode::PUSH1 && op <= opcode::PUSH32 {
            // Skip the push bytes.
            //
            // For more context on the math, see: https://github.com/bluealloy/revm/blob/007b8807b5ad7705d3cacce4d92b89d880a83301/crates/revm/src/interpreter/contract.rs#L114-L115
            i += (op - opcode::PUSH1 + 1) as usize;
            cumulative_push_size += (op - opcode::PUSH1 + 1) as usize;
        }
        i += 1;
    }

    pc_ic_map
}

/// A map of instruction counters to program counters.
pub type ICPCMap = BTreeMap<usize, usize>;

/// Builds a mapping from instruction counters to program counters.
pub fn build_ic_pc_map(_spec: SpecId, code: &[u8]) -> ICPCMap {
    let mut ic_pc_map: ICPCMap = ICPCMap::new();

    let mut i = 0;
    let mut cumulative_push_size = 0;
    while i < code.len() {
        let op = code[i];
        ic_pc_map.insert(i - cumulative_push_size, i);
        if op >= opcode::PUSH1 && op <= opcode::PUSH32 {
            // Skip the push bytes.
            //
            // For more context on the math, see: https://github.com/bluealloy/revm/blob/007b8807b5ad7705d3cacce4d92b89d880a83301/crates/revm/src/interpreter/contract.rs#L114-L115
            i += (op - opcode::PUSH1 + 1) as usize;
            cumulative_push_size += (op - opcode::PUSH1 + 1) as usize;
        }
        i += 1;
    }

    ic_pc_map
}

/// Given an ABI and selector, it tries to find the respective function.
pub fn get_function(
    contract_name: &str,
    selector: &FixedBytes,
    abi: &Abi,
) -> eyre::Result<Function> {
    abi.functions()
        .find(|func| func.short_signature().as_slice() == selector.as_slice())
        .cloned()
        .wrap_err(format!(
            "{contract_name} does not have the selector {selector:?}"
        ))
}

// TODO: Add this once solc is removed from this crate
pub use ethers::solc::utils::RuntimeOrHandle;

/*
use tokio::runtime::{Handle, Runtime};

#[derive(Debug)]
pub enum RuntimeOrHandle {
    Runtime(Runtime),
    Handle(Handle),
}

impl Default for RuntimeOrHandle {
    fn default() -> Self {
        Self::new()
    }
}

impl RuntimeOrHandle {
    pub fn new() -> RuntimeOrHandle {
        match Handle::try_current() {
            Ok(handle) => RuntimeOrHandle::Handle(handle),
            Err(_) => RuntimeOrHandle::Runtime(Runtime::new().expect("Failed to start runtime")),
        }
    }

    pub fn block_on<F: std::future::Future>(&self, f: F) -> F::Output {
        match &self {
            RuntimeOrHandle::Runtime(runtime) => runtime.block_on(f),
            RuntimeOrHandle::Handle(handle) => tokio::task::block_in_place(|| handle.block_on(f)),
        }
    }
}
*/
