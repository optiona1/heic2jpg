use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use indicatif::{ProgressBar, ProgressStyle};
use rayon::prelude::*;
use rustyline::DefaultEditor;
use walkdir::WalkDir;

fn main() {
    // 1. 交互式读取目录
    let root = loop {
        let mut rl = DefaultEditor::new().expect("readline 初始化失败");
        let line = rl
            .readline("请输入 HEIC 所在目录（支持拖拽）: ")
            .expect("读取输入失败");
        let line = line.trim().trim_matches('"').trim_matches('\''); // 去掉拖拽时自动加的引号
        let p = Path::new(line);
        if !p.exists() {
            println!("路径不存在，请重新输入！");
            continue;
        }
        if !p.is_dir() {
            println!("路径不是目录，请重新输入！");
            continue;
        }
        break p.canonicalize().unwrap();
    };

    println!("扫描目录: {}", root.display());

    // 2. 收集 HEIC
    let heics: Vec<PathBuf> = WalkDir::new(&root)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.path()
                .extension()
                .map_or(false, |ext| ext.to_ascii_lowercase() == "heic")
        })
        .map(|e| e.path().to_owned())
        .collect();

    if heics.is_empty() {
        println!("目录下未找到 HEIC 文件，按回车退出。");
        std::io::stdin().read_line(&mut String::new()).unwrap();
        return;
    }

    println!("共发现 {} 个 HEIC 文件，准备转换...", heics.len());

    // 3. 进度条
    let pb = Arc::new(ProgressBar::new(heics.len() as u64));
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} {msg}")
            .unwrap()
            .progress_chars("#>-"),
    );

    let ok_cnt = Arc::new(AtomicUsize::new(0));
    let err_cnt = Arc::new(AtomicUsize::new(0));

    // 4. 并行转换
    heics.par_iter().for_each(|src| {
        let mut dst = src.clone();
        dst.set_extension("jpg");

        if dst.exists() {
            pb.inc(1);
            return;
        }

        let status = Command::new("magick")
            .arg(src)
            .arg("-quality")
            .arg("90")
            .arg(&dst)
            .status();

        match status {
            Ok(st) if st.success() => {
                ok_cnt.fetch_add(1, Ordering::Relaxed);
            }
            _ => {
                eprintln!("转换失败：{}", src.display());
                err_cnt.fetch_add(1, Ordering::Relaxed);
            }
        }
        pb.inc(1);
    });

    pb.finish_with_message("完成");
    println!(
        "成功：{}，失败：{}",
        ok_cnt.load(Ordering::Relaxed),
        err_cnt.load(Ordering::Relaxed)
    );

    println!("按回车退出...");
    std::io::stdin().read_line(&mut String::new()).unwrap();
}
