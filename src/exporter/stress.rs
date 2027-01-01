//! Opt-in long-running integration check. Use only with a verified PS session.
use super::*;
use crate::files::{collect_dropped, collect_folder};
use std::{env, io::Write, process::Command};

const STATE: &str = r#"(function(){
    var s=[app.documents.length,app.documents.length?app.activeDocument.id:0];
    for(var i=0;i<app.documents.length;i++){
        var d=app.documents[i];
        s.push(d.id,d.width.as("px"),d.height.as("px"),d.layers.length,d.saved,d.historyStates.length);
    }
    return s.join("|");
})()"#;

const CREATE: &str = r#"(function(dir) {
    var u=app.preferences.rulerUnits,dialogs=app.displayDialogs;
    function seed(kind,w,h) {
        var d=app.documents.add(w,h,72,"__stress_"+kind,NewDocumentMode.RGB,DocumentFill.WHITE);
        function rect(parent,name,x,y,r,b,red) {
            var a=parent.artLayers.add();a.name=name;
            var c=new SolidColor();c.rgb.red=red;c.rgb.green=100;c.rgb.blue=145;
            d.selection.select([[x,y],[r,y],[r,b],[x,b]]);
            d.selection.fill(c);d.selection.deselect();
        }
        try {
            var tif=kind=="placeholder"||kind=="mixed";
            if(kind=="main"||kind=="mixed"||kind=="placeholder"){
                var m=d.layerSets.add();m.name="MAIN";
                if(kind=="placeholder")m.artLayers.add();
                else {
                    rect(m,"product",120,220,w-120,h-220,60);
                    rect(m,"detail",240,240,w/2,h/2,180);
                    var hidden=m.artLayers.add();hidden.visible=false;hidden.allLocked=true;
                }
            }
            if(kind=="art")rect(d,"SIZE",200,160,w-200,h-160,80);
            else if(kind!="main"){
                var s=d.layerSets.add();s.name="SIZE";
                if(kind=="empty")s.artLayers.add();
                else {
                    if(kind!="mixed")rect(s,"product",160,120,w-160,h-120,35);
                    rect(s,"label",200,h/2,w-200,h/2+15,240);
                    rect(s,"rule",220,h/2-120,230,h/2+60,230);
                }
            }
            var opt=tif?new TiffSaveOptions():new PhotoshopSaveOptions();opt.layers=true;
            if(!tif)opt.maximizeCompatibility=true;
            d.saveAs(new File(dir+"/"+kind+(tif?".tif":".psd")),opt,true);
        } finally {d.close(SaveOptions.DONOTSAVECHANGES);}
    }
    try {
        app.preferences.rulerUnits=Units.PIXELS;app.displayDialogs=DialogModes.NO;
        seed("size",2400,1600);seed("placeholder",2000,2000);seed("mixed",3000,2000);
        seed("main",2400,1800);seed("art",1600,2400);seed("empty",2000,2000);seed("small",800,600);
        return "ok";
    } finally {app.preferences.rulerUnits=u;app.displayDialogs=dialogs;}
})"#;

#[test]
#[ignore = "requires an empty, verified Photoshop session and layered MAIN.psd / SIZE.psb copies"]
fn live_layered_batch() {
    let pid = env::var("STRESS_PS_PID").unwrap().parse::<u32>().unwrap();
    let input = PathBuf::from(env::var_os("STRESS_INPUT").unwrap());
    let out = PathBuf::from(env::var_os("STRESS_REPORT").unwrap());
    assert!(input.is_absolute() && out.is_absolute());
    let manager = PhotoshopComDefault::default();
    let target = preflight_photoshop(&manager).unwrap();
    assert_eq!(target.running_pid, Some(pid));
    assert_eq!(photoshop_process_ids(), [pid]);
    let app = ComApp::connect_or_launch(&target).unwrap();
    verify_version(&app, &target).unwrap();
    let prefs = "String(app.preferences.rulerUnits)+'|'+String(app.displayDialogs)";
    let before = app.do_javascript(prefs).unwrap();
    let check_session = || {
        assert_eq!(app.exited_pid(0).unwrap(), None);
        assert_eq!(photoshop_process_ids(), [pid]);
        assert_eq!(app.do_javascript(STATE).unwrap(), "0|0");
        assert_eq!(app.do_javascript(prefs).unwrap(), before);
    };
    check_session();
    let items = collect_dropped(&[input.join("MAIN.psd"), input.join("SIZE.psb")], false);
    assert_eq!(items.len(), 2);
    fs::create_dir(&out).unwrap();
    let settings = ExportSettings {
        open_folder: false,
        resume_after_ps_exit: false,
        ..Default::default()
    };
    let mut log = BatchLog::new(&out, items.len());
    let mut done = 0;
    let mut finished = false;
    run_batch_export(
        &manager,
        &items,
        &[out.clone(), out.clone()],
        &settings,
        false,
        &mut log,
        |event| match event {
            BatchEvent::Started {
                total,
                target_label,
            } => {
                assert_eq!(total, items.len());
                println!("START {target_label} pid={pid}");
            }
            BatchEvent::FileDone { index, result } => {
                println!("file {index}: {result:?}");
                assert_eq!(index, done);
                assert!(result.ok && !result.skipped_boundary && !result.skipped_enlargement);
                assert_eq!(result.main_type, ["main_set", "size_only"][index]);
                let name = ["MAIN", "SIZE"][index];
                assert_eq!(Path::new(&result.jpg_path), out.join(format!("{name}.jpg")));
                assert_eq!(
                    Path::new(&result.tif_path),
                    out.join("TIFF").join(format!("{name}.tif"))
                );
                check_session();
                done += 1;
            }
            BatchEvent::Finished {
                skipped_enlargement,
                skipped_boundary,
                unexpected_errors,
                restarts,
                ..
            } => {
                assert!(skipped_enlargement.is_empty() && skipped_boundary.is_empty());
                assert!(unexpected_errors.is_empty(), "{unexpected_errors:?}");
                assert_eq!(restarts, 0);
                finished = true;
            }
            other => panic!("Unexpected event: {other:?}"),
        },
    );
    assert!(finished && done == items.len());
    assert_eq!(log.handle.take_warning(), None);
    for name in ["MAIN", "SIZE"] {
        let mut jpg_size = None;
        for ext in ["jpg", "tif"] {
            let tiff = ext == "tif";
            let dir = if tiff { out.join("TIFF") } else { out.clone() };
            let file = dir.join(format!("{name}.{ext}"));
            let bytes = file.metadata().unwrap().len();
            assert!(bytes > 0);
            let path = serde_json::to_string(&file.to_string_lossy().replace('\\', "/")).unwrap();
            let size = app
                .do_javascript(&format!(
                    r#"(function(){{
                    if(app.documents.length) throw Error("Session changed");
                    var d=null, dialogs=app.displayDialogs, f=new File({path});
                    try {{
                        app.displayDialogs=DialogModes.NO;
                        d=app.open(f);
                        if(d.fullName.fsName!==f.fsName) throw Error("Wrong output");
                        var w=Math.round(d.width.as("px")),h=Math.round(d.height.as("px"));
                        var hist=d.histogram,bins=0;
                        for(var i=0;i<hist.length;i++) if(hist[i]) bins++;
                        if(bins<2 || Math.min(w,h)!==1500) throw Error("Blank or wrong size");
                        if({tiff} && d.layers.length<2) throw Error("Flattened TIFF");
                        if({tiff} && "{name}"==="SIZE" && !d.layerSets.getByName("SIZE").visible)
                            throw Error("Hidden SIZE");
                        return w+"x"+h;
                    }} finally {{
                        try {{if(d)d.close(SaveOptions.DONOTSAVECHANGES);}}
                        finally {{app.displayDialogs=dialogs;}}
                    }}
                }})()"#
                ))
                .unwrap();
            println!("verified {name}.{ext} {size} bytes={bytes}");
            if tiff {
                assert_eq!(Some(size), jpg_size);
            } else {
                jpg_size = Some(size);
            }
            check_session();
        }
    }

    // Drop just one input with another layered document already open.
    // Re-submitting the open document itself must not change or close it.
    let guard = out.join("TIFF/MAIN.tif");
    let path = serde_json::to_string(&guard.to_string_lossy().replace('\\', "/")).unwrap();
    let id: u32 = app
        .do_javascript(&format!(
            r#"(function(){{
        if(app.documents.length) throw Error("Workspace changed");
        var dialogs=app.displayDialogs,f=new File({path});
        try {{
            app.displayDialogs=DialogModes.NO;
            var d=app.open(f);
            if(d.fullName.fsName!==f.fsName) throw Error("Wrong guard document");
            return String(d.id);
        }} finally {{app.displayDialogs=dialogs;}}
    }})()"#
        ))
        .unwrap()
        .parse()
        .unwrap();
    let original = app.do_javascript(STATE).unwrap();
    let temp = tempfile::tempdir_in(&out).unwrap();
    let dest = temp.path().to_owned();
    let skipped = export_single_file(&app, &guard, &dest, &settings, 0).unwrap();
    assert!(!skipped.ok && skipped.message.contains("已在 Photoshop 打开"));
    assert_eq!(app.do_javascript(STATE).unwrap(), original);
    let dropped = collect_dropped(&[input.join("SIZE.psb")], false);
    assert_eq!(dropped.len(), 1);
    let mut log = BatchLog::new(&dest, 1);
    let mut exported = false;
    run_batch_export(
        &manager,
        &dropped,
        std::slice::from_ref(&dest),
        &settings,
        false,
        &mut log,
        |event| match event {
            BatchEvent::Started { total: 1, .. } => {}
            BatchEvent::FileDone { index: 0, result } => {
                assert!(result.ok && result.main_type == "size_only", "{result:?}");
                assert_eq!(app.do_javascript(STATE).unwrap(), original);
                assert!(dest.join("SIZE.jpg").is_file() && dest.join("TIFF/SIZE.tif").is_file());
                exported = true;
            }
            BatchEvent::Finished { restarts: 0, .. } if exported => {}
            other => panic!("Single drop: {other:?}"),
        },
    );
    assert!(exported);
    assert_eq!(app.do_javascript(STATE).unwrap(), original);
    app.do_javascript(&format!(r#"(function(){{
        var d=app.activeDocument;
        if(app.documents.length!==1 || d.id!=={id} || !d.saved || d.fullName.fsName!==new File({path}).fsName)
            throw Error("Guard changed");
        d.close(SaveOptions.DONOTSAVECHANGES);
        return "ok";
    }})()"#)).unwrap();
    check_session();
    println!("verified single drop: auto-close, pre-opened source skipped, guard {id} preserved");
}

#[test]
#[ignore = "requires an explicitly selected PS session and Python with Pillow"]
fn live_mixed_stress() {
    run_mixed(Scenario::WithSkips);
}

#[test]
#[ignore = "requires a verified PS session and Python with Pillow"]
fn live_export_log() {
    run_mixed(Scenario::MissingSource);
}

#[test]
#[ignore = "requires an empty PS 2022 session and verifies desktop log cleanup"]
fn live_ps2022_150() {
    run_mixed(Scenario::Continuous);
}

#[test]
#[ignore = "20 real PS 2022 exports; optional normal exit after #13 requires explicit opt-in and zero docs"]
fn live_ps2022_check_images() {
    run_mixed(Scenario::CheckImages);
}

#[derive(PartialEq)]
enum Scenario {
    CheckImages,
    Continuous,
    WithSkips,
    MissingSource,
}

fn run_mixed(scenario: Scenario) {
    const CUT: usize = 13;
    let images = scenario == Scenario::CheckImages;
    let exit_test = images && env::var("STRESS_EXIT_AFTER_13").as_deref() == Ok("yes");
    let continuous = scenario == Scenario::Continuous || images;
    let log_test = scenario == Scenario::MissingSource;
    let pid: u32 = env::var("STRESS_PS_PID").unwrap().parse().unwrap();
    let expected = env::var("STRESS_DOC_STATE").unwrap();
    let python = env::var("STRESS_PYTHON").unwrap();
    let report = PathBuf::from(env::var("STRESS_REPORT").unwrap());
    fs::create_dir(&report).unwrap();
    let mut log = fs::File::create(report.join("progress.csv")).unwrap();
    writeln!(
        log,
        "index,case,outcome,elapsed_ms,ps_mb,jpg_bytes,tif_bytes"
    )
    .unwrap();

    let manager = PhotoshopComDefault::default();
    let target = preflight_photoshop(&manager).unwrap();
    assert_eq!(target.running_pid, Some(pid));
    if continuous {
        assert!(target.version.starts_with("23."));
        if !images || exit_test {
            assert_eq!(expected, "0|0");
        }
    }
    assert_eq!(photoshop_process_ids(), [pid]);
    let app = ComApp::connect_or_launch(&target).unwrap();
    verify_version(&app, &target).unwrap();
    let current_pid = std::cell::Cell::new(pid);
    let check_session = |allow_wait: bool| {
        let started = Instant::now();
        let mut waiting = false;
        loop {
            assert_eq!(photoshop_process_ids(), [current_pid.get()]);
            let check = ComApp::attach_only(&target.prog_id).unwrap();
            verify_version(&check, &target).unwrap();
            // History is only accessible on the active Photoshop document.
            // If a concurrent tool has opened a preview, wait for it to leave.
            let state = if images && current_open_doc_count(&check).is_some_and(|n| n > 1) {
                "multiple documents".to_string()
            } else {
                check.do_javascript(STATE).unwrap()
            };
            if state == expected {
                if waiting {
                    println!("Original session confirmed after {:?}", started.elapsed());
                }
                break;
            }
            // Other test tools can briefly have their own document open. Do not
            // touch or close it. Only resume after the exact baseline returns.
            assert!(
                continuous && allow_wait && started.elapsed() < Duration::from_secs(180),
                "PS 文档状态发生变化，实际 {state}，预期 {expected}"
            );
            if !waiting {
                println!("Waiting for the empty PS test session, state={state}");
                waiting = true;
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    };
    check_session(false);
    let prefs = "String(app.preferences.rulerUnits)+'|'+String(app.displayDialogs)";
    let before = app.do_javascript(prefs).unwrap();
    let dir = tempfile::tempdir_in(&report).unwrap();
    let path = serde_json::to_string(&dir.path().to_string_lossy().replace('\\', "/")).unwrap();
    assert_eq!(
        app.do_javascript(&format!("{CREATE}({path});")).unwrap(),
        "ok"
    );
    check_session(true);
    let input = dir.path().join("批量 压测");
    fs::create_dir(&input).unwrap();
    let mut kinds = Vec::new();
    let mut valid = 0;
    let count = match scenario {
        Scenario::CheckImages => 20,
        Scenario::Continuous => 150,
        Scenario::WithSkips => 154,
        Scenario::MissingSource => 35,
    };
    let expected_skips = if continuous { 0 } else { 2 };
    for n in 1..=count {
        let kind = match n {
            8 if log_test => "empty",
            12 | 30 if log_test => "small",
            25 if log_test => "missing",
            24 | 101 if !continuous => "empty",
            51 | 149 if !continuous => "small",
            _ => {
                let k = ["size", "placeholder", "mixed", "main", "art"][valid % 5];
                valid += 1;
                k
            }
        };
        let ext = if matches!(kind, "placeholder" | "mixed") {
            "tif"
        } else {
            "psd"
        };
        let template = if kind == "missing" { "main" } else { kind };
        fs::copy(
            dir.path().join(format!("{template}.{ext}")),
            input.join(format!("{n:03}_{kind}.{ext}")),
        )
        .unwrap();
        kinds.push(kind);
    }
    let mut items = collect_folder(&input, false);
    if log_test {
        // Simulate a queued source no longer being available at export time.
        items[24].source_path = input.join("025_missing_source.psd");
    }
    assert_eq!(items.len(), kinds.len());
    let out = items[0].source_export_dir.clone();
    let settings = ExportSettings {
        open_folder: false,
        resume_after_ps_exit: exit_test || !images,
        ..Default::default()
    };
    assert!(!settings.allow_ps_restart);
    let mut done = 0;
    let mut finished = false;
    let mut errors = Vec::new();
    let mb = || process_memory_mb(current_pid.get()).unwrap_or(0);
    let mut restart_events = 0;
    let mut previous = Vec::new();
    let limit = memory_restart_threshold_mb();
    let start = Instant::now();
    writeln!(log, "0,start,ready,0,{},0,0", mb()).unwrap();
    let mut batch_log = if continuous {
        BatchLog::on_desktop(items.len())
    } else {
        BatchLog::new(&report, items.len())
    };
    assert_eq!(batch_log.handle.take_warning(), None);
    let path = batch_log.pending_path();
    println!("Pending {}", path.display());
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run_batch_export(
            &manager,
            &items,
            &vec![out.clone(); items.len()],
            &settings,
            false,
            &mut batch_log,
            |ev| match ev {
                BatchEvent::Started {
                    total,
                    target_label,
                } => {
                    assert_eq!(total, items.len());
                    println!(
                        "START {target_label} pid={pid} files={total} PS={} MiB",
                        mb()
                    );
                }
                BatchEvent::RestartingPs { reason } if exit_test => {
                    assert_eq!(done, CUT);
                    assert_eq!(restart_events, 0);
                    assert!(reason.contains("第 14 份"));
                    assert!(app.exited_pid(0).unwrap().is_some());
                    println!("{reason}");
                    restart_events += 1;
                }
                BatchEvent::FileDone { index, result } => {
                    assert_eq!(index, done);
                    done += 1;
                    if exit_test && done == CUT + 1 {
                        assert_eq!(restart_events, 1);
                        let ids = photoshop_process_ids();
                        assert_eq!(ids.len(), 1);
                        assert_ne!(ids[0], pid);
                        current_pid.set(ids[0]);
                        let fresh = preflight_photoshop(&manager).unwrap();
                        assert_eq!(fresh.path, target.path);
                        assert_eq!(fresh.version, target.version);
                        assert_eq!(fresh.prog_id, target.prog_id);
                        check_session(false);
                        println!("After recovery: PID={} version={}", ids[0], fresh.version);
                    }
                    let k = kinds[index];
                    let stem = format!("{done:03}_{k}");
                    let bytes = |p| fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                    let j = bytes(out.join(format!("{stem}.jpg")));
                    let t = bytes(out.join("TIFF").join(format!("{stem}.tif")));
                    let status = if result.ok {
                        "ok"
                    } else if result.skipped_boundary {
                        "boundary"
                    } else if result.skipped_enlargement {
                        "enlarge"
                    } else {
                        "error"
                    };
                    let mem = mb();
                    let ms = start.elapsed().as_millis();
                    writeln!(log, "{done},{k},{status},{ms},{mem},{j},{t}").unwrap();
                    if done % 10 == 0 || !result.ok || done == items.len() {
                        println!("{done}/{} {k} {status} {ms}ms PS={mem} MiB", items.len());
                        if result.ok {
                            check_session(true);
                        }
                    }
                    assert!(mem < limit, "PS memory threshold reached");
                    let correct = match k {
                        "empty" => status == "boundary" && j == 0 && t == 0,
                        "small" => status == "enlarge" && j == 0 && t == 0,
                        "missing" => status == "error" && result.message.contains("打开源文件"),
                        _ => {
                            result.ok
                                && j > 0
                                && t > 0
                                && result.main_type
                                    == if matches!(k, "mixed" | "main") {
                                        "main_set"
                                    } else {
                                        "size_only"
                                    }
                        }
                    };
                    if !correct {
                        errors.push(format!("{stem} {result:?}"));
                    }
                    if exit_test && done <= CUT {
                        for file in [
                            out.join(format!("{stem}.jpg")),
                            out.join("TIFF").join(format!("{stem}.tif")),
                        ] {
                            previous.push((
                                file.clone(),
                                fs::metadata(file).unwrap().modified().unwrap(),
                            ));
                        }
                        if done == CUT {
                            assert!(errors.is_empty());
                            assert_eq!(app.exited_pid(0).unwrap(), None);
                            check_session(false);
                            let closing = ComApp::attach_only(&target.prog_id).unwrap();
                            assert_eq!(restart_candidate(&closing, &target), Some(pid));
                            println!("Testing external exit after #{CUT} with zero open documents");
                            graceful_quit_photoshop(closing, pid).unwrap();
                            assert_eq!(app.exited_pid(1000).unwrap(), Some(pid));
                        }
                    }
                }
                BatchEvent::Finished {
                    restarts,
                    skipped_enlargement,
                    skipped_boundary,
                    unexpected_errors,
                    ..
                } => {
                    assert_eq!(restarts, usize::from(exit_test));
                    assert_eq!(
                        (skipped_enlargement.len(), skipped_boundary.len()),
                        (expected_skips, expected_skips)
                    );
                    assert_eq!(unexpected_errors.len(), usize::from(log_test), "{errors:?}");
                    finished = true;
                }
                other => panic!("{other:?}"),
            },
        )
    }));
    if let Err(payload) = run {
        let reason = payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied())
            .unwrap_or("测试断言失败");
        batch_log.finish(Some(&format!("测试会话或资源检查失败：{reason}")));
        std::panic::resume_unwind(payload);
    }
    assert!(errors.is_empty(), "{errors:?}");
    assert!(finished && done == items.len());
    assert_eq!(batch_log.handle.take_warning(), None);
    let text = batch_log.transcript();
    let saved = path.with_extension("").with_extension("log");
    assert!(!path.exists());
    for (file, modified) in previous {
        assert_eq!(fs::metadata(file).unwrap().modified().unwrap(), modified);
    }
    if !continuous || exit_test {
        assert_eq!(fs::read_to_string(&saved).unwrap(), text);
    }
    if continuous {
        assert_eq!(saved.exists(), exit_test);
        if exit_test {
            println!("Saved log {}", saved.display());
            assert_eq!(text.matches("【PS 已退出】").count(), 1);
            assert!(text.contains("【续导成功】从第 14 份开始"));
        }
        let lines: Vec<_> = text.lines().filter(|s| s.contains("【文件")).collect();
        let queue: Vec<_> = text.lines().filter(|s| s.contains("【队列】")).collect();
        assert_eq!(lines.len(), count * 2);
        assert_eq!(queue.len(), count);
        for (i, item) in items.iter().enumerate() {
            let src = &item.source_path;
            let stem = src.file_stem().unwrap().to_str().unwrap();
            let key = format!("{}/{} | {} |", i + 1, count, src.display());
            assert!(queue[i].contains(&format!(
                "【队列】{}/{} | {} → {}",
                i + 1,
                count,
                src.display(),
                out.display()
            )));
            assert!(lines[2 * i].contains(&format!("【文件开始】{key}")));
            let result = lines[2 * i + 1];
            assert!(result.contains(&format!("【文件成功】{key}")));
            let expected_pid = if i < CUT { pid } else { current_pid.get() };
            assert!(result.contains(&format!("PID={expected_pid} ")));
            for (fmt, file) in [
                ("JPG", out.join(format!("{stem}.jpg"))),
                ("TIFF", out.join("TIFF").join(format!("{stem}.tif"))),
            ] {
                assert!(result.contains(&format!(
                    " | {fmt}={} |",
                    file.display().to_string().replace('\\', "/")
                )));
                assert!(file.is_file());
            }
            let original = dir
                .path()
                .join(kinds[i])
                .with_extension(src.extension().unwrap());
            assert!(
                fs::read(src).unwrap() == fs::read(original).unwrap(),
                "source file changed: {stem}"
            );
        }
        assert!(text.lines().last().unwrap().contains(&format!(
            "【批次结束】 | 总数={count} 成功={count} 跳过=0 失败=0 结果未知=0 未开始=0 重启={}",
            usize::from(exit_test)
        )));
    }
    assert_eq!(text.matches("【文件开始】").count(), count);
    assert_eq!(text.matches("【文件成功】").count(), valid);
    assert_eq!(text.matches("【文件跳过").count(), expected_skips * 2);
    assert!(text.contains("【批次结束】"));
    if log_test {
        assert!(text.contains("【文件失败】25/35"));
        assert!(text.contains("【文件成功】26/35"));
        assert!(text.contains("成功=30 跳过=4 失败=1 结果未知=0 未开始=0"));
    }
    check_session(true);
    let last = ComApp::attach_only(&target.prog_id).unwrap();
    assert_eq!(before, last.do_javascript(prefs).unwrap());
    println!(
        "Export completed: {:?}. Checking all files.",
        start.elapsed()
    );
    let status = Command::new(python)
        .args([
            "-c",
            r#"
import csv,sys
from pathlib import Path
from PIL import Image
out=Path(sys.argv[1])
dims={'size':(2250,1500),'art':(1500,2250)}
with open(sys.argv[2],'x',newline='') as f:
    writer=csv.writer(f)
    writer.writerow(['file','width','height','bytes','layers','nonwhite_pixels'])
    files=sorted(out.rglob('*.jpg'))+sorted(out.rglob('*.tif'))
    assert len(files)==int(sys.argv[3])*2
    for p in files:
        k=p.stem.split('_')[1]
        with Image.open(p) as im:
            im.load()
            assert im.size==dims.get(k,(1500,1500)),p
            nonwhite=sum(im.getchannel(0).histogram()[:200])
            assert nonwhite > im.width*im.height*0.001,p
            layered=im.format=='TIFF' and 37724 in im.tag_v2
            if im.format=='TIFF' and k!='main': assert layered,p
            writer.writerow([p.name,*im.size,p.stat().st_size,int(layered),nonwhite])
print('Decoded and verified',len(files),'images')
"#,
        ])
        .arg(&out)
        .arg(report.join("verified.csv"))
        .arg(valid.to_string())
        .status()
        .unwrap();
    assert!(status.success());
    dir.close().unwrap();
    println!("PASS: {valid} JPG + {valid} TIFF, {} expected skips, {restart_events} restarts, document state checked.", expected_skips*2);
}
