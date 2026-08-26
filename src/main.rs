// ============================================================================
//  markov_chinese —— 单文件可执行程序（GUI 子系统，双击无黑色控制台窗口）
//
//  行为：
//    - 双击启动（不带任何参数）→ 打开原生 GUI 窗口
//    - 在终端里带参数运行   → 以命令行方式输出结果（输出可重定向到管道/文件）
//
//  说明：本程序采用 GUI 子系统，因此双击时 Windows 不会额外弹出一个 cmd 黑窗；
//  但在终端里带参数运行时，它仍会继承一个可用的标准输出，命令行使的输出正常。
//
//  本文件是唯一入口；GUI 逻辑在 src/gui.rs，核心算法在 src/lib.rs。
// ============================================================================

#![windows_subsystem = "windows"]

use std::env;
use std::process;

mod gui;

use markov_chinese::*;

// ----------------------------------------------------------------------------
// 命令行参数
// ----------------------------------------------------------------------------
struct Args {
    file: Option<String>,
    dict_file: Option<String>,
    order: usize,
    len: usize,
    count: usize,
    seed: u64,
    char_mode: bool,
}

fn print_help() {
    println!(
        "用法: markov_chinese.exe [选项]\n\
         \n\
         用马尔科夫链生成中文文本。默认按「词」切分；可用 --char 改为按「字符」切分。\n\
         双击（不带参数）会打开图形界面；在终端里带参数运行则输出到命令行。\n\
         \n\
         选项:\n\
         \x20 -f, --file <路径>     指定 UTF-8 语料文件（否则用内置语料）\n\
         \x20 -d, --dict <路径>     指定词典文件（每行一个词；否则用内置词典）\n\
         \x20 -n, --order <整数>    马尔科夫阶数 N（默认 2）\n\
         \x20 -l, --len <整数>      每句最大 token 数（默认 40）\n\
         \x20 -c, --count <整数>    生成的句子数量（默认 3）\n\
         \x20 -s, --seed <整数>     随机种子（默认当前时间，固定后可复现）\n\
         \x20     --char            使用字符级切分（默认是词级）\n\
         \x20     --gui             强制打开图形界面\n\
         \x20 -h, --help            显示帮助\n\
         \n\
         示例:\n\
         \x20 markov_chinese.exe -c 3\n\
         \x20 markov_chinese.exe -f corpus.txt -n 3 -l 40 -c 5 -s 7\n\
         \x20 markov_chinese.exe --char -c 3"
    );
}

fn parse_args() -> Args {
    let mut args = Args {
        file: None,
        dict_file: None,
        order: 2,
        len: 40,
        count: 3,
        seed: seed_from_now(),
        char_mode: false,
    };

    let mut it = env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "-f" | "--file" => args.file = it.next(),
            "-d" | "--dict" => args.dict_file = it.next(),
            "-n" | "--order" => {
                args.order = it.next().and_then(|s| s.parse().ok()).filter(|&v| v >= 1).unwrap_or(2)
            }
            "-l" | "--len" => args.len = it.next().and_then(|s| s.parse().ok()).unwrap_or(40),
            "-c" | "--count" => args.count = it.next().and_then(|s| s.parse().ok()).unwrap_or(3),
            "-s" | "--seed" => {
                args.seed = it.next().and_then(|s| s.parse().ok()).unwrap_or_else(seed_from_now)
            }
            "--char" => args.char_mode = true,
            "--gui" => {
                gui::run_gui();
                process::exit(0);
            }
            "-h" | "--help" => {
                print_help();
                process::exit(0);
            }
            other => {
                eprintln!("未知参数: {}\n", other);
                print_help();
                process::exit(1);
            }
        }
    }
    args
}

/// 命令行主流程：读语料 →（可选）读词典 → 生成 → 打印
fn cli_main(args: &Args) {
    let corpus = match &args.file {
        Some(p) => std::fs::read_to_string(p).unwrap_or_else(|e| {
            eprintln!("无法读取语料文件 {}: {}", p, e);
            process::exit(1);
        }),
        None => builtin_corpus().to_string(),
    };

    let lines: Vec<String> = if args.char_mode {
        generate_char(&corpus, args.order, args.len, args.count, args.seed)
    } else {
        let dict = match &args.dict_file {
            Some(p) => Dict::from_file(p).unwrap_or_else(|e| {
                eprintln!("无法读取词典文件 {}: {}", p, e);
                process::exit(1);
            }),
            None => Dict::builtin(),
        };
        generate_word(&corpus, args.order, args.len, args.count, args.seed, &dict)
    };

    println!(
        "=== 马尔科夫链生成中文 ({}级，随机种子 {}) ===",
        if args.char_mode { "字符" } else { "词" },
        args.seed
    );

    for (i, line) in lines.iter().enumerate() {
        println!("{}. {}", i + 1, line);
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();

    // 不带任何参数 → 双击场景，打开图形界面；带参数 → 命令行模式
    if args.len() > 1 {
        cli_main(&parse_args());
    } else {
        gui::run_gui();
    }
}
