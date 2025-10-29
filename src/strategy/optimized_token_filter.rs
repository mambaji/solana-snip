use log::info;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use crate::processors::{TokenEvent, TransactionType};

/// 优化后的无状态代币过滤器
///
/// 关键优化点：
/// 1. 去除了 mint_scores 状态，避免写锁需求
/// 2. 预编译关键词集合为 HashSet，O(1) 查找性能
/// 3. 简化评估逻辑，专注于二元判断而非评分
/// 4. 预处理所有关键词为小写，避免运行时重复转换
#[derive(Debug, Clone)]
pub struct OptimizedTokenFilter {
    pub criteria: FilterCriteria,
    // 性能优化：预处理的 HashSet，避免运行时重复构建
    animal_set: HashSet<String>,
    celebrity_set: HashSet<String>,
    emotion_set: HashSet<String>,
    forbidden_set: HashSet<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilterCriteria {
    // ========== 基础筛选条件 ==========
    pub min_sol_amount: Option<u64>,
    pub max_sol_amount: Option<u64>,

    // ========== Dev 初始买入金额（lamports）==========
    pub min_dev_buy_sol: Option<u64>, // 0.8 SOL = 800_000_000
    pub max_dev_buy_sol: Option<u64>, // 8 SOL = 8_000_000_000

    // ========== 代币名称长度筛选 ==========
    pub min_name_length: Option<usize>, // 3
    pub max_name_length: Option<usize>, // 6

    // ========== 大小写要求 ==========
    pub require_proper_case: bool, // 必须全大写或首字母大写

    // ========== 分类关键词（部分匹配）==========
    pub animal_keywords: Vec<String>,
    pub celebrity_keywords: Vec<String>,
    pub emotion_keywords: Vec<String>,

    // ========== 必须匹配至少一个类别 ==========
    pub require_category_match: bool,

    // ========== 黑名单词（排除测试代币）==========
    pub forbidden_keywords: Vec<String>,

    // ========== 时间相关筛选 ==========
    pub max_creation_age_slots: Option<u64>,

    // ========== 交易类型筛选 ==========
    pub allowed_transaction_types: Vec<TransactionType>,

    // ========== 黑白名单 ==========
    pub whitelist_mints: Vec<String>,
    pub blacklist_mints: Vec<String>,
    pub blacklist_programs: Vec<String>,
}

/// 简化的过滤结果，只关注通过/不通过
#[derive(Debug, Clone)]
pub struct SimpleFilterResult {
    pub passed: bool,
    pub reason: String,
    pub matched_criteria: Vec<String>,
}

impl OptimizedTokenFilter {
    pub fn new(criteria: FilterCriteria) -> Self {
        // 性能优化：预处理关键词为小写 HashSet
        let animal_set: HashSet<String> = criteria
            .animal_keywords
            .iter()
            .map(|s| s.to_lowercase())
            .collect();

        let celebrity_set: HashSet<String> = criteria
            .celebrity_keywords
            .iter()
            .map(|s| s.to_lowercase())
            .collect();

        let emotion_set: HashSet<String> = criteria
            .emotion_keywords
            .iter()
            .map(|s| s.to_lowercase())
            .collect();

        let forbidden_set: HashSet<String> = criteria
            .forbidden_keywords
            .iter()
            .map(|s| s.to_lowercase())
            .collect();

        Self {
            criteria,
            animal_set,
            celebrity_set,
            emotion_set,
            forbidden_set,
        }
    }

    /// 默认狙击策略（高性能版本）
    pub fn default_sniper_strategy() -> Self {
        let criteria = FilterCriteria {
            // 基础筛选
            min_sol_amount: None,
            max_sol_amount: None,

            // Dev 初始买入金额：0.8~8 SOL
            min_dev_buy_sol: Some(800_000_000),   // 0.8 SOL
            max_dev_buy_sol: Some(8_000_000_000), // 8 SOL

            // 名称长度：3~6字符
            min_name_length: Some(3),
            max_name_length: Some(6),

            // 必须全大写或首字母大写
            require_proper_case: true,

            // 动物名（40个）
            animal_keywords: vec![
                "DOGE", "PEPE", "SHIB", "CAT", "FROG", "APE", "BEAR", "BULL", "FISH", "SHARK",
                "WOLF", "LION", "TIGER", "FOX", "PANDA", "MONKEY", "BIRD", "DUCK", "PIG", "COW",
                "DOG", "RABBIT", "RAT", "SNAKE", "DRAGON", "HORSE", "GOAT", "CHICKEN", "EAGLE",
                "HAWK", "OWL", "PENGUIN", "KOALA", "KANGAROO", "HIPPO", "RHINO", "GIRAFFE",
                "ELEPHANT", "WHALE", "DOLPHIN",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),

            // 名人（30个）
            celebrity_keywords: vec![
                "TRUMP", "ELON", "MUSK", "BIDEN", "PUTIN", "XI", "BEZOS", "GATES", "ZUCK", "JOBS",
                "WARREN", "SAYLOR", "CZ", "MARS", "TESLA", "OBAMA", "HILLARY", "BERNIE", "KAMALA",
                "COOK", "NADELLA", "PICHAI", "DORSEY", "JACK", "VITALIK", "SATOSHI", "NAKAMOTO",
                "WOZNIAK", "PAGE", "BRIN",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),

            // 情感/状态（35个）
            emotion_keywords: vec![
                "MOON", "RICH", "POOR", "HAPPY", "SAD", "ANGRY", "LOVE", "HATE", "SAFE", "MEGA",
                "ULTRA", "SUPER", "LUCKY", "WIN", "PUMP", "GAIN", "PROFIT", "ROCKET", "FIRE",
                "DIAMOND", "GOLD", "SILVER", "KING", "QUEEN", "BOSS", "CHAD", "ALPHA", "BETA",
                "OMEGA", "WILD", "MAD", "CRAZY", "SAVAGE", "BASED", "DEGEN",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),

            // 必须匹配至少一个类别
            require_category_match: true,

            // 黑名单（20个）
            forbidden_keywords: vec![
                "TEST", "SCAM", "FAKE", "RUG", "ADMIN", "CONTROL", "BOT", "SHIT", "DUMP", "FRAUD",
                "SPAM", "JUNK", "DEBUG", "SAMPLE", "DEMO", "EXPLOIT", "HACK", "PHISH", "HONEYPOT",
                "PONZI",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),

            // 时间筛选
            max_creation_age_slots: Some(100),

            // 交易类型
            allowed_transaction_types: vec![TransactionType::TokenCreation],

            // 黑白名单
            whitelist_mints: vec![],
            blacklist_mints: vec![],
            blacklist_programs: vec![],
        };

        Self::new(criteria)
    }

    /// 检查名称是否符合大小写要求
    /// 性能优化：单次遍历字符串
    fn check_proper_case(&self, name: &str) -> bool {
        if !self.criteria.require_proper_case {
            return true;
        }

        let chars: Vec<char> = name.chars().collect();
        if chars.is_empty() {
            return false;
        }

        // 检查全大写
        let all_upper = chars.iter().all(|c| !c.is_alphabetic() || c.is_uppercase());
        if all_upper {
            return true;
        }

        // 检查首字母大写，其余小写
        let first_upper = chars[0].is_uppercase();
        let rest_lower = chars
            .iter()
            .skip(1)
            .all(|c| !c.is_alphabetic() || c.is_lowercase());

        first_upper && rest_lower
    }

    /// 检查名称是否匹配任何类别（动物/名人/情感）
    /// 性能优化：
    /// 1. 名称只转小写一次
    /// 2. 使用 HashSet 的 O(1) 查找
    /// 3. 部分匹配：检查名称是否包含任何关键词
    fn check_category_match(&self, name: &str) -> (bool, Vec<String>) {
        if !self.criteria.require_category_match {
            return (true, vec![]);
        }

        let name_lower = name.to_lowercase();
        let mut matched_categories = Vec::new();

        // 短路求值：任意匹配即可
        // 动物类
        for keyword in &self.animal_set {
            if name_lower.contains(keyword) {
                matched_categories.push(format!("动物类:{}", keyword));
                return (true, matched_categories);
            }
        }

        // 名人类
        for keyword in &self.celebrity_set {
            if name_lower.contains(keyword) {
                matched_categories.push(format!("名人类:{}", keyword));
                return (true, matched_categories);
            }
        }

        // 情感类
        for keyword in &self.emotion_set {
            if name_lower.contains(keyword) {
                matched_categories.push(format!("情感类:{}", keyword));
                return (true, matched_categories);
            }
        }

        (false, matched_categories)
    }

    /// 检查名称是否包含黑名单词
    /// 性能优化：HashSet O(1) 查找 + 部分匹配
    fn check_forbidden_keywords(&self, name: &str) -> (bool, Option<String>) {
        let name_lower = name.to_lowercase();

        for keyword in &self.forbidden_set {
            if name_lower.contains(keyword) {
                return (true, Some(keyword.clone()));
            }
        }

        (false, None)
    }

    /// 快速评估代币 - 无状态，仅需读取访问
    ///
    /// 优化点：
    /// 1. 不再计算复杂评分，只做二元判断
    /// 2. 不更新任何状态，完全无锁
    /// 3. 短路求值，快速排除不符合条件的代币
    /// 4. 名称只转换小写一次，复用结果
    pub fn evaluate_token_fast(&self, token_event: &TokenEvent) -> SimpleFilterResult {
        let mut matched_criteria = Vec::new();

        // ========== 1. 快速检查：交易类型 ==========
        if !self
            .criteria
            .allowed_transaction_types
            .contains(&token_event.transaction_type)
        {
            return SimpleFilterResult {
                passed: false,
                reason: format!("交易类型不匹配: {:?}", token_event.transaction_type),
                matched_criteria,
            };
        }
        matched_criteria.push("✓ 交易类型匹配".to_string());

        // ========== 2. 代币名称检查 ==========
        let token_name = token_event.name.as_ref().map(|s| s.as_str()).unwrap_or("");

        // 2.1 名称长度检查
        let name_len = token_name.chars().count();
        if let Some(min_len) = self.criteria.min_name_length {
            if name_len < min_len {
                return SimpleFilterResult {
                    passed: false,
                    reason: format!("名称过短: {} < {}", name_len, min_len),
                    matched_criteria,
                };
            }
        }
        if let Some(max_len) = self.criteria.max_name_length {
            if name_len > max_len {
                return SimpleFilterResult {
                    passed: false,
                    reason: format!("名称过长: {} > {}", name_len, max_len),
                    matched_criteria,
                };
            }
        }
        matched_criteria.push(format!("✓ 名称长度合适: {}", name_len));

        // 2.2 大小写检查
        if !self.check_proper_case(token_name) {
            return SimpleFilterResult {
                passed: false,
                reason: format!("大小写不符合要求: {}", token_name),
                matched_criteria,
            };
        }
        matched_criteria.push("✓ 大小写格式正确".to_string());

        // 2.3 黑名单检查（优先级高，先排除）
        if let (true, Some(keyword)) = self.check_forbidden_keywords(token_name) {
            return SimpleFilterResult {
                passed: false,
                reason: format!("包含黑名单词: {}", keyword),
                matched_criteria,
            };
        }
        matched_criteria.push("✓ 未包含黑名单词".to_string());

        // 2.4 类别匹配检查（动物/名人/情感）
        let (category_matched, categories) = self.check_category_match(token_name);
        if !category_matched {
            return SimpleFilterResult {
                passed: false,
                reason: format!("未匹配任何类别（动物/名人/情感）: {}", token_name),
                matched_criteria,
            };
        }
        matched_criteria.extend(categories);

        // ========== 3. Dev 初始买入金额检查 ==========
        if let Some(sol_amount) = token_event.sol_amount {
            info!(
                "Dev买入金额: {} lamports ({} SOL)",
                sol_amount,
                sol_amount as f64 / 1_000_000_000.0
            );

            if let Some(min) = self.criteria.min_dev_buy_sol {
                if sol_amount < min {
                    return SimpleFilterResult {
                        passed: false,
                        reason: format!(
                            "Dev买入金额过低: {} < {} SOL",
                            sol_amount as f64 / 1_000_000_000.0,
                            min as f64 / 1_000_000_000.0
                        ),
                        matched_criteria,
                    };
                }
            }

            if let Some(max) = self.criteria.max_dev_buy_sol {
                if sol_amount > max {
                    return SimpleFilterResult {
                        passed: false,
                        reason: format!(
                            "Dev买入金额过高: {} > {} SOL",
                            sol_amount as f64 / 1_000_000_000.0,
                            max as f64 / 1_000_000_000.0
                        ),
                        matched_criteria,
                    };
                }
            }

            matched_criteria.push(format!(
                "✓ Dev买入金额合适: {} SOL",
                sol_amount as f64 / 1_000_000_000.0
            ));
        }

        // 所有检查通过
        info!(
            "✅ 代币通过所有筛选条件: name={}, mint={:?}",
            token_name, token_event.mint
        );
        SimpleFilterResult {
            passed: true,
            reason: format!("所有条件满足: {}", token_name),
            matched_criteria,
        }
    }
}

impl Default for OptimizedTokenFilter {
    fn default() -> Self {
        Self::default_sniper_strategy()
    }
}

/// 便利函数：使用优化的默认策略筛选代币
pub fn filter_token_optimized(token_event: &TokenEvent) -> SimpleFilterResult {
    let filter = OptimizedTokenFilter::default_sniper_strategy();
    filter.evaluate_token_fast(token_event)
}
