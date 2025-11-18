use anchor_lang::prelude::*;

declare_id!("AEkSMMHM58SrvX46C4qnWB3Mj2mpGhQXQYPXck6Tx9Kc");

#[program]
pub mod swap_executor {
    use super::*;

    pub fn initialize(ctx: Context<Initialize>) -> Result<()> {
        msg!("Greetings from: {:?}", ctx.program_id);
        Ok(())
    }
}

#[derive(Accounts)]
pub struct Initialize {}
