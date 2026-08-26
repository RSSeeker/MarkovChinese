// ============================================================================
//  markov_chinese — 共享库
//
//  提供：
//    - 随机数（SplitMix64，无需外部 crate）
//    - 中文「词级切分」：基于内置/自定义词典的正向最大匹配
//    - 马尔科夫链（词级 / 字符级）建模与生成
//
//  本库没有任何第三方依赖，全部用 std 实现。
// ============================================================================

use std::collections::HashMap;
use std::collections::HashSet;
use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

// ----------------------------------------------------------------------------
// 随机数生成器：SplitMix64
// ----------------------------------------------------------------------------
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn from_seed(seed: u64) -> Self {
        Rng { state: seed }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }

    #[inline]
    pub fn range(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as usize
        }
    }
}

pub fn seed_from_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0xACE1)
}

// ----------------------------------------------------------------------------
// 标点处理
// ----------------------------------------------------------------------------
pub const SENT_END: &[char] = &['。', '！', '？', '；', '.', '!', '?', ';'];

/// 判断一个「token」(可能是词，也可能是单个字符) 是否为句末标点。
pub fn is_sent_end(token: &str) -> bool {
    let mut it = token.chars();
    match (it.next(), it.next()) {
        (Some(c), None) => SENT_END.contains(&c),
        _ => false,
    }
}

/// 是否是「词性」字符（中文汉字 / 字母 / 数字）。否则按标点处理。
#[inline]
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric()
}

// ----------------------------------------------------------------------------
// 词典
// ----------------------------------------------------------------------------
pub struct Dict {
    set: HashSet<String>,
    max_len: usize,
}

impl Dict {
    pub fn from_words(words: &[String]) -> Dict {
        let mut set = HashSet::with_capacity(words.len());
        let mut max_len = 0usize;
        for w in words {
            let w = w.trim();
            if w.is_empty() {
                continue;
            }
            let len = w.chars().count();
            if len > max_len {
                max_len = len;
            }
            set.insert(w.to_string());
        }
        Dict { set, max_len }
    }

    /// 使用内置常用词词典
    pub fn builtin() -> Dict {
        Dict::from_words(&builtin_words())
    }

    /// 从文件加载词典：每行一个词（支持多行）
    pub fn from_file(path: &str) -> io::Result<Dict> {
        let text = std::fs::read_to_string(path)?;
        let words: Vec<String> = text.lines().map(|l| l.trim().to_string()).collect();
        Ok(Dict::from_words(&words))
    }
}

/// 内置词典（常用词 + 演示语料里的重点词）。
/// 词之间用空白（空格 / 换行）分隔即可。
fn builtin_words() -> Vec<String> {
    let raw = "的 了 是 在 和 有 我 你 他 她 它 我们 你们 他们 这 那 个 一 不 很 就 都 也 还 又 要 会 能 可 以 因为 所以 但是 而且 如果 虽然 然后 现在 已经 正在 将要 可以 应该 可能 记得 觉得 知道 明白 喜欢 希望 努力 坚持 习惯\
    人们 自己 大家 生活 工作 学习 时间 世界 国家 社会 文化 历史 科学 技术 程序 系统 语言 文字 词汇 句子 阅读 思考 练习 方法 关键 问题 答案 知识 经验 能力 结果 开始 结束 帮助 改变 实现 使用 进行 通过 利用 拥有 成为 达到 提高 降低 增加 减少 产生 需要 提供 处理 计算 存储 显示 输入 输出\
    城市 街道 高楼 窗户 灯光 夜晚 清晨 阳光 天空 大地 河流 山川 森林 树木 叶子 花朵 果实 微风 云朵 雪花 鸟儿 鱼儿 孩子 老人 朋友 家庭 美食 米饭 饺子 面包 水果 苹果 香蕉 蔬菜 鸡蛋 牛奶\
    春天 夏天 秋天 冬天 季节 万物 百花 绿树 落叶 白雪 时间 流水 故事 梦想 未来 可能 力量 希望 热情 心情 微笑 眼泪\
    人工智能 机器 学习 深度 神经 网络 算法 模型 数据 概率 统计 规律 状态 转移 生成 预测 随机 信息 马尔科夫链 数学 自然语言处理 智能 理解 对话 匹配 语言模型 语料 训练 特征 决策 优化\
    计算机 云计算 大数据 自动化 智能体 机器人 数字 信息 互联网 传感器 芯片 内存 处理器 开发 工程师 平台 接口 版本 更新 效率 性能 调度 资源 负载 并发 线程 进程 缓存\
    清晨 窗台 睁开眼睛 一天 起来 窗外 传来 鸟叫 枝头 空气 淡淡 花香 厨房 一杯 温水 事情 早饭 认真 写字台 整整齐齐 电脑 屏幕 注意力 手头 任务 车流 早晨 忙碌 有序 妈妈 午餐 锅里 热气 香味 房间 家人 围坐 桌边 大家 聊天 气氛 融洽 午后 天气 闷热 乌云 下雨 大雨 雨点 敲打 花草 雨停 清新 彩虹 院子 水坑 笑声 傍晚 夕阳 晚霞 湖面 散步 柳树 随风 摆动 小船 水面 路灯 夜色 降临 盛装 温暖 人来人往 路边 小店 水果 沙发 拿起 书里 引人入胜 沉浸 不知不觉 月亮 悄悄 升起 月光 洒进 温柔 安静 合上 书本 准备 休息 平平淡淡 充实 耐心 遇到 难题 放弃 思考 办法 一点一滴 积累 每天 进步 长期 收获 开阔 眼界 增长 见识 愉快 积极 心态 面对 困难 勇敢 冷静 相信 走得更远 田野 嫩绿 大树 枝繁叶茂 果园 硕果累累 银装素裹 一年四季 各有 成长 不停 脚步 珍惜 眼前 过好 越来越 保持 热爱 奔赴 山海 惊喜 午后 清茶 音乐 旋律 舒缓 优美 闭上眼睛 感受 安宁 踏实 目标 分解 步骤 完成 不懂 问题 优秀 样子 学到 日记 记录 点滴 照片 回忆 偶尔 相聚 喜欢 飞快 坚持 锻炼 身体 早睡早起 精神 饱满 温柔 收拾 干净 明亮 好书 智者 交谈 写作 思路 清晰 表达 能力 练出来 看到 幸福 热汤 感动 感恩 平凡 日子 眼光 心中 微笑 快乐 希望";
    raw.split_whitespace().map(|s| s.to_string()).collect()
}

// ----------------------------------------------------------------------------
// 语料处理：字符级 token / 词级 token
// ----------------------------------------------------------------------------

/// 字符级：每个非空白字符作为一个 token（标点也算一个 token）
pub fn char_tokens(text: &str) -> Vec<String> {
    text.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_string())
        .collect()
}

/// 词级：正向最大匹配切分。空白跳过，标点单独成 token，未登录词退化成单字。
pub fn segment(text: &str, dict: &Dict) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0usize;

    while i < n {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if !is_word_char(c) {
            // 标点 / 符号，作为独立 token
            out.push(c.to_string());
            i += 1;
            continue;
        }
        // 正向最大匹配：从最长候选开始尝试
        let max_want = dict.max_len.min(n - i);
        let mut matched: Option<String> = None;
        let mut matched_len = 1usize; // 兜底：单字
        for len in (1..=max_want).rev() {
            let sub: String = chars[i..i + len].iter().collect();
            if dict.set.contains(&sub) {
                matched = Some(sub);
                matched_len = len;
                break;
            }
        }
        out.push(matched.unwrap_or_else(|| c.to_string()));
        i += matched_len;
    }

    out
}

// ----------------------------------------------------------------------------
// 马尔科夫链（基于字符串 token 序列，词级/字符级通用）
// ----------------------------------------------------------------------------

/// 链模型：状态 -> 下一个 token 列表；全部状态；句子起始状态。
pub type Chain = (
    HashMap<Vec<String>, Vec<String>>, // 状态 -> 下一个 token 列表
    Vec<Vec<String>>,                  // 全部状态
    Vec<Vec<String>>,                  // 句子起始状态（紧跟句末标点之后）
);

/// 阶数 N：状态 = 连续的 N 个 token，值为「下一个 token」（重复表示概率）。
pub fn build_chain(tokens: &[String], order: usize) -> Chain {
    let mut trans: HashMap<Vec<String>, Vec<String>> = HashMap::new();

    if tokens.len() <= order {
        return (trans, Vec::new(), Vec::new());
    }

    let n = tokens.len();
    for i in 0..(n - order) {
        let state = tokens[i..i + order].to_vec();
        let next = tokens[i + order].clone();
        trans.entry(state).or_default().push(next);
    }

    let states: Vec<Vec<String>> = trans.keys().cloned().collect();

    // 收集“句子起始”状态：其第一个 token 紧跟句末标点之后（或位于语料开头）
    let mut start_states: Vec<Vec<String>> = Vec::new();
    for i in 0..(n - order) {
        let starts_sentence = if i == 0 { true } else { is_sent_end(&tokens[i - 1]) };
        if starts_sentence {
            let st = tokens[i..i + order].to_vec();
            if trans.contains_key(&st) {
                start_states.push(st);
            }
        }
    }

    (trans, states, start_states)
}

/// 一个 token 是否完全由标点/符号组成（即没有词性字符）。
#[inline]
fn is_punct_token(token: &str) -> bool {
    token.chars().all(|c| !is_word_char(c))
}

/// 一些通常只出现在句中的虚词/介词，不适合作为句子开头——用它们开头会产生碎片。
const FORBIDDEN_START: &[&str] = &[
    "的", "了", "是", "在", "很", "就", "都", "也", "还", "又", "已", "经", "被", "把", "将",
    "和", "与", "从", "向", "对", "让", "于", "之", "而", "且", "或", "并", "则", "所", "以",
    "为", "更", "最", "及", "跟", "给", "往", "由", "沿", "朝", "正在", "已经", "叫做", "非常",
    "十分", "越来越", "一直", "就是", "只是", "然后", "于是",
];

#[inline]
fn is_forbidden_start(token: &str) -> bool {
    FORBIDDEN_START.contains(&token)
}

/// 生成一句的 token 序列：从随机「句子起始状态」出发，按转移概率推进，
/// 直到句末标点或达到最大 token 数。
fn generate_one(
    chain: &Chain,
    max_tokens: usize,
    rng: &mut Rng,
) -> Vec<String> {
    let (trans, states, start_states) = chain;
    if states.is_empty() {
        return Vec::new();
    }

    // 优先从「句子起始状态」里挑选起点；若没有则退回全部状态
    let pool: &Vec<Vec<String>> = if start_states.is_empty() { states } else { start_states };

    // 起点要求：第一个 token 不是标点/虚词，最后一个 token 不是句末标点
    let start_candidates: Vec<&Vec<String>> = pool
        .iter()
        .filter(|s| {
            let first_ok = s
                .first()
                .map_or(false, |t| !is_punct_token(t) && !is_forbidden_start(t));
            let last_ok = s.last().map_or(false, |t| !is_sent_end(t));
            first_ok && last_ok
        })
        .collect();

    let start: &Vec<String> = if start_candidates.is_empty() {
        &pool[rng.range(pool.len())]
    } else {
        start_candidates[rng.range(start_candidates.len())]
    };

    let mut out: Vec<String> = start.clone();
    let mut state: Vec<String> = start.clone();

    loop {
        if out.len() >= max_tokens {
            break;
        }
        if out.last().map_or(false, |t| is_sent_end(t)) {
            break;
        }
        match trans.get(&state) {
            Some(nexts) if !nexts.is_empty() => {
                let nxt = nexts[rng.range(nexts.len())].clone();
                out.push(nxt.clone());
                state.remove(0);
                state.push(nxt);
            }
            _ => break,
        }
    }

    out
}

/// 生成 count 句。max_tokens 每句最大 token 数，min_tokens 每句最小 token 数（过滤碎片）。
pub fn generate_from_tokens(
    tokens: &[String],
    order: usize,
    max_tokens: usize,
    count: usize,
    seed: u64,
    min_tokens: usize,
) -> Vec<String> {
    let chain = build_chain(tokens, order);
    let mut rng = Rng::from_seed(seed);
    let mut lines = Vec::with_capacity(count);

    for _ in 0..count {
        let mut seq: Vec<String> = Vec::new();
        // 反复采样，直到句子达到最小长度（避免碎片），最多尝试若干次后采用最后结果
        for attempt in 0..60 {
            let s = generate_one(&chain, max_tokens, &mut rng);
            if s.len() >= min_tokens || attempt == 59 {
                seq = s;
                break;
            }
        }
        let mut line: String = seq.concat();
        // 若末尾无标点，补一个句号，便于阅读
        if !line.is_empty() && !line.ends_with(|c: char| SENT_END.contains(&c)) {
            line.push('。');
        }
        lines.push(line);
    }

    lines
}

/// 字符级生成
pub fn generate_char(corpus: &str, order: usize, max_tokens: usize, count: usize, seed: u64) -> Vec<String> {
    let tokens = char_tokens(corpus);
    generate_from_tokens(&tokens, order, max_tokens, count, seed, 4)
}

/// 词级生成（用给定词典切分）
pub fn generate_word(corpus: &str, order: usize, max_tokens: usize, count: usize, seed: u64, dict: &Dict) -> Vec<String> {
    let tokens = segment(corpus, dict);
    generate_from_tokens(&tokens, order, max_tokens, count, seed, 4)
}

// ----------------------------------------------------------------------------
// 内置演示语料（日常生活的自然语句集合，词汇/语法覆盖较广）
// ----------------------------------------------------------------------------
pub fn builtin_corpus() -> &'static str {
    "清晨的阳光洒在窗台上。我慢慢睁开眼睛，新的一天开始了。窗外传来清脆的鸟叫声。\
     鸟儿在枝头跳来跳去。空气里弥漫着淡淡的花香。我走到厨房，给自己倒了一杯温水。\
     今天有很多事情要做。吃过早饭，我开始认真工作。写字台收拾得整整齐齐。\
     电脑屏幕亮了起来。我把注意力集中在手头的任务上。窗外车流渐渐多了起来。\
     城市的早晨总是忙碌而有序。妈妈在厨房里准备午餐。锅里的粥冒着热气。\
     香味飘满了整个房间。一家人围坐在桌边。大家边吃边聊，气氛十分融洽。\
     午后，天气变得有些闷热。天空飘来几朵乌云。不一会儿就下起了大雨。\
     雨点噼里啪啦敲打着窗户。窗外的花草喝饱了水。雨停后，空气变得格外清新。\
     天边出现了一道彩虹。孩子们高兴地跑出院子。他们踩着小水坑，笑声不断。\
     傍晚，夕阳把天空染成了红色。晚霞映在湖面上，美极了。我沿着河边散步。\
     河边的柳树随风摆动。几只小船缓缓划过水面。远处的路灯一盏盏亮起。\
     夜色慢慢降临。城市换上了灯光的盛装。高楼里透出温暖的灯光。街道上人来人往。\
     我在路边的小店买了些水果。回到家，我泡了一壶茶。坐到沙发上，我拿起一本书。\
     书里的故事引人入胜。我渐渐沉浸在阅读中。时间不知不觉过去了。\
     窗外的月亮悄悄升起。月光洒进房间，温柔而安静。我合上书本，准备休息。\
     生活就是这样，平平淡淡，却很充实。学习是一件需要耐心的事情。\
     遇到难题时，不要轻易放弃。多思考，多练习，总会找到办法。\
     知识是靠一点一滴积累起来的。每天进步一点点，长期下来就是很大的收获。\
     读书让人开阔眼界。旅行让人增长见识。和朋友聊天让人心情愉快。\
     保持积极的心态十分重要。面对困难，要勇敢而冷静。相信自己，才能走得更远。\
     春天的田野一片嫩绿。夏天的大树枝繁叶茂。秋天的果园硕果累累。\
     冬天的世界银装素裹。一年四季，各有各的美。我们都在慢慢长大。\
     时间从不停止脚步。珍惜眼前的人，过好每一天。生活总会越来越好。\
     保持热爱，奔赴山海。生活中总有一些小小的惊喜。找个安静的午后，泡上一杯清茶。\
     音乐声在房间里轻轻流淌。旋律舒缓而优美。我闭上眼睛，感受这一刻的安宁。\
     做完一件重要的事，心里特别踏实。把大目标分解成小步骤，一步一步去完成。\
     遇到不懂的问题，就多问一问。和优秀的人在一起，会学到很多东西。\
     每天写一点日记，记录生活的点滴。照片留住美好的回忆。\
     偶尔和朋友聚一聚，聊聊天，多好啊。做喜欢的事情，时间过得飞快。\
     坚持锻炼，身体会越来越好。早睡早起，精神饱满。要对自己好一点，也要对别人温柔。\
     把房间收拾干净，心情也跟着明亮。读一本好书，就像和一位智者交谈。\
     写作能让思路更加清晰。表达能力是可以练出来的。不怕慢，就怕站。\
     只要肯努力，总会看到希望。幸福有时很简单，一碗热汤就够了。\
     感恩每一个平凡的日子。愿你眼里有光，心中有爱。生活虽苦，但要学会微笑。\
     平凡的日子里，藏着真正的快乐。一年又一年，我们都在成长。\
     希望明天会比今天更好。"
}
