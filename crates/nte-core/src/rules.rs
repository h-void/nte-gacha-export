use serde::{Deserialize, Serialize};

use crate::model::PoolGroup;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GachaRule {
    pub rule_id: String,
    pub pool_group: PoolGroup,
    pub hard_pity_s: u32,
    pub soft_pity_start_s: Option<u32>,
    pub hard_up_pity_s: Option<u32>,
    /// Featured UP win probability on an S-Class hit (percentage 0..=100), if applicable.
    pub pickup_win_rate_s: Option<u32>,
    pub has_guarantee_s: bool,
}

pub fn rule_for_pool(pool: PoolGroup) -> GachaRule {
    match pool {
        PoolGroup::LimitedCharacter => GachaRule {
            rule_id: "monopoly_limited".to_string(),
            pool_group: pool,
            hard_pity_s: 90,
            soft_pity_start_s: Some(70),
            hard_up_pity_s: Some(90),
            pickup_win_rate_s: Some(100),
            has_guarantee_s: false,
        },
        PoolGroup::StandardCharacter => GachaRule {
            rule_id: "monopoly_standard".to_string(),
            pool_group: pool,
            hard_pity_s: 90,
            soft_pity_start_s: Some(70),
            hard_up_pity_s: None,
            pickup_win_rate_s: None,
            has_guarantee_s: false,
        },
        PoolGroup::ArcResearch => GachaRule {
            rule_id: "fork_lottery_s".to_string(),
            pool_group: pool,
            hard_pity_s: 60,
            soft_pity_start_s: None,
            hard_up_pity_s: Some(80),
            pickup_win_rate_s: Some(25),
            has_guarantee_s: true,
        },
        PoolGroup::MysteryBox => GachaRule {
            rule_id: "mystery_box".to_string(),
            pool_group: pool,
            hard_pity_s: 15,
            soft_pity_start_s: None,
            hard_up_pity_s: Some(15),
            pickup_win_rate_s: None,
            has_guarantee_s: false,
        },
    }
}
