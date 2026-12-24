//! Developer harness for MAFIA EMPIRE. Not shipped in the installer.
//!
//! Commands:
//!   me-simctl version
//!   me-simctl prove [--data-dir <dir>]
//!   me-simctl run-script [--seed N] [--days N] [--script <file>]
//!   me-simctl balance [--seed N]
//!   me-simctl ipc <dashboard | create-world | jobs | start-job | businesses | collect-income | buy-business | staff-business | upgrade-business | sell-business | close-business | crew | hire-helper | train-skill | train-helper | assign-helper | dismiss-helper | properties | buy-property | sell-property | lease-property | end-property-lease | claim-district | district-detail | guard-district | hire-guard | dismiss-guard | press-rival | declare-war | attack-district | offer-truce | demand-tribute | bribe-official | lay-low | hire-lawyer | jail-lawyer | pay-fixer | order-crew | serve-jail-day | buy-campaign-perk | new-game | acknowledge-celebration> --data-dir <dir> [--request <json>]

use std::path::PathBuf;
use std::process::ExitCode;

fn print_usage() {
    eprintln!(
        "usage: me-simctl <version | prove [--data-dir <dir>] | run-script [--seed N] [--days N] [--script <file>] | balance [--seed N] | ipc <dashboard | create-world | jobs | start-job | businesses | collect-income | buy-business | staff-business | upgrade-business | sell-business | close-business | crew | hire-helper | train-skill | train-helper | assign-helper | dismiss-helper | properties | buy-property | sell-property | lease-property | end-property-lease | claim-district | district-detail | guard-district | hire-guard | dismiss-guard | press-rival | declare-war | attack-district | offer-truce | demand-tribute | bribe-official | lay-low | hire-lawyer | jail-lawyer | pay-fixer | order-crew | serve-jail-day | buy-campaign-perk> --data-dir <dir> [--request <json>]>"
    );
}

fn print_version() -> ExitCode {
    let info = me_app::app_info();
    match serde_json::to_string_pretty(&info) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("cannot print version: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run_proof(args: &mut impl Iterator<Item = String>) -> ExitCode {
    let mut data_dir: Option<PathBuf> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => match args.next() {
                Some(value) => data_dir = Some(PathBuf::from(value)),
                None => {
                    eprintln!("--data-dir needs a path");
                    return ExitCode::from(2);
                }
            },
            other => {
                eprintln!("unknown argument: {other}");
                print_usage();
                return ExitCode::from(2);
            }
        }
    }

    let dir = data_dir.unwrap_or_else(|| std::env::temp_dir().join("mafia-empire-proof"));
    match me_app::prove_sqlite(&dir) {
        Ok(probe) => match serde_json::to_string_pretty(&probe) {
            Ok(text) => {
                println!("{text}");
                if probe.save_roundtrip_ok && probe.integrity_ok {
                    ExitCode::SUCCESS
                } else {
                    eprintln!("proof failed: roundtrip or integrity check returned false");
                    ExitCode::FAILURE
                }
            }
            Err(error) => {
                eprintln!("cannot print proof: {error}");
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            eprintln!("proof failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run_script(args: &mut impl Iterator<Item = String>) -> ExitCode {
    let mut seed: u64 = 1;
    let mut days: u64 = me_sim::DEFAULT_REPLAY_DAYS;
    let mut script_path: Option<PathBuf> = None;
    while let Some(arg) = args.next() {
        let mut number = |name: &str| -> Result<u64, String> {
            match args.next() {
                Some(value) => value
                    .parse::<u64>()
                    .map_err(|_| format!("{name} needs a whole number, got '{value}'")),
                None => Err(format!("{name} needs a value")),
            }
        };
        match arg.as_str() {
            "--seed" => match number("--seed") {
                Ok(value) => seed = value,
                Err(message) => {
                    eprintln!("{message}");
                    return ExitCode::from(2);
                }
            },
            "--days" => match number("--days") {
                Ok(value) => days = value,
                Err(message) => {
                    eprintln!("{message}");
                    return ExitCode::from(2);
                }
            },
            "--script" => match args.next() {
                Some(value) => script_path = Some(PathBuf::from(value)),
                None => {
                    eprintln!("--script needs a path");
                    return ExitCode::from(2);
                }
            },
            other => {
                eprintln!("unknown argument: {other}");
                print_usage();
                return ExitCode::from(2);
            }
        }
    }

    let script = match script_path {
        Some(path) => {
            let text = match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("cannot read script {}: {error}", path.display());
                    return ExitCode::FAILURE;
                }
            };
            match serde_json::from_str::<me_sim::Script>(&text) {
                Ok(script) => script,
                Err(error) => {
                    eprintln!("cannot parse script {}: {error}", path.display());
                    return ExitCode::FAILURE;
                }
            }
        }
        None => me_sim::Script::default_30_day(),
    };

    match me_sim::run_script(seed, days, &script) {
        Ok(report) => match serde_json::to_string_pretty(&report) {
            Ok(text) => {
                println!("{text}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("cannot print report: {error}");
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            eprintln!("replay failed: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Dev bridge used by the browser preview (Vite middleware) and by tools.
/// Prints the engine JSON on success; prints a plain error sentence on stderr
/// and exits non-zero on failure.
fn run_balance(args: &mut impl Iterator<Item = String>) -> ExitCode {
    let mut seed: u64 = 1;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seed" => match args.next() {
                Some(value) => match value.parse::<u64>() {
                    Ok(parsed) => seed = parsed,
                    Err(_) => {
                        eprintln!("--seed needs a whole number, got '{value}'");
                        return ExitCode::from(2);
                    }
                },
                None => {
                    eprintln!("--seed needs a value");
                    return ExitCode::from(2);
                }
            },
            other => {
                eprintln!("unknown argument: {other}");
                print_usage();
                return ExitCode::from(2);
            }
        }
    }
    match me_app::run_balance_report(seed) {
        Ok(report) => match serde_json::to_string_pretty(&report) {
            Ok(text) => {
                println!("{text}");
                if report.first_ten_minutes.pass_first_session {
                    ExitCode::SUCCESS
                } else {
                    eprintln!("first-session gap is over 60 seconds");
                    ExitCode::FAILURE
                }
            }
            Err(error) => {
                eprintln!("cannot print balance report: {error}");
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            eprintln!("balance failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run_ipc(args: &mut impl Iterator<Item = String>) -> ExitCode {
    let Some(command) = args.next() else {
        print_usage();
        return ExitCode::from(2);
    };
    let mut data_dir: Option<PathBuf> = None;
    let mut request: Option<String> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => match args.next() {
                Some(value) => data_dir = Some(PathBuf::from(value)),
                None => {
                    eprintln!("--data-dir needs a path");
                    return ExitCode::from(2);
                }
            },
            "--request" => match args.next() {
                Some(value) => request = Some(value),
                None => {
                    eprintln!("--request needs a JSON value");
                    return ExitCode::from(2);
                }
            },
            other => {
                eprintln!("unknown argument: {other}");
                print_usage();
                return ExitCode::from(2);
            }
        }
    }
    let Some(dir) = data_dir else {
        eprintln!("--data-dir is required");
        return ExitCode::from(2);
    };
    let result = match command.as_str() {
        "dashboard" => json_of(me_app::get_dashboard(&dir)),
        "acknowledge-celebration" => {
            let text = request.unwrap_or_else(|| "{}".to_owned());
            match serde_json::from_str::<me_app::CelebrationRequest>(&text) {
                Ok(body) => json_of(me_app::acknowledge_celebration(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "buy-campaign-perk" => {
            let Some(text) = request else {
                eprintln!("buy-campaign-perk needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::BuyCampaignPerkRequest>(&text) {
                Ok(body) => json_of(me_app::buy_campaign_perk(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "new-game" => {
            let text = request.unwrap_or_else(|| "{}".to_owned());
            match serde_json::from_str::<me_app::NewGameRequest>(&text) {
                Ok(body) => json_of(me_app::new_game(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "create-world" => {
            let Some(text) = request else {
                eprintln!("create-world needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::CreateWorldRequest>(&text) {
                Ok(body) => json_of(me_app::create_solo_world(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "jobs" => json_of(me_app::get_jobs_screen(&dir)),
        "start-job" => {
            let Some(text) = request else {
                eprintln!("start-job needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::StartJobRequest>(&text) {
                Ok(body) => json_of(me_app::start_job(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "businesses" => json_of(me_app::get_businesses_screen(&dir)),
        "collect-income" => {
            let Some(text) = request else {
                eprintln!("collect-income needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::CollectIncomeRequest>(&text) {
                Ok(body) => json_of(me_app::collect_income(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "buy-business" => {
            let Some(text) = request else {
                eprintln!("buy-business needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::BuyBusinessRequest>(&text) {
                Ok(body) => json_of(me_app::buy_business(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "staff-business" => {
            let Some(text) = request else {
                eprintln!("staff-business needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::StaffBusinessRequest>(&text) {
                Ok(body) => json_of(me_app::staff_business(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "upgrade-business" => {
            let Some(text) = request else {
                eprintln!("upgrade-business needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::UpgradeBusinessRequest>(&text) {
                Ok(body) => json_of(me_app::upgrade_business(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "sell-business" => {
            let Some(text) = request else {
                eprintln!("sell-business needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::BusinessIdRequest>(&text) {
                Ok(body) => json_of(me_app::sell_business(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "close-business" => {
            let Some(text) = request else {
                eprintln!("close-business needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::BusinessIdRequest>(&text) {
                Ok(body) => json_of(me_app::close_business(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "crew" => json_of(me_app::get_crew_screen(&dir)),
        "dismiss-helper" => {
            let Some(text) = request else {
                eprintln!("dismiss-helper needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::DismissHelperRequest>(&text) {
                Ok(body) => json_of(me_app::dismiss_helper(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "hire-helper" => {
            let Some(text) = request else {
                eprintln!("hire-helper needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::HireHelperRequest>(&text) {
                Ok(body) => json_of(me_app::hire_helper(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "train-skill" => {
            let Some(text) = request else {
                eprintln!("train-skill needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::TrainSkillRequest>(&text) {
                Ok(body) => json_of(me_app::train_skill(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "train-helper" => {
            let Some(text) = request else {
                eprintln!("train-helper needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::TrainHelperRequest>(&text) {
                Ok(body) => json_of(me_app::train_helper(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "assign-helper" => {
            let Some(text) = request else {
                eprintln!("assign-helper needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::AssignHelperRequest>(&text) {
                Ok(body) => json_of(me_app::assign_helper(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "properties" => json_of(me_app::get_properties_screen(&dir)),
        "buy-property" => {
            let Some(text) = request else {
                eprintln!("buy-property needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::BuyPropertyRequest>(&text) {
                Ok(body) => json_of(me_app::buy_property(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "sell-property" => {
            let Some(text) = request else {
                eprintln!("sell-property needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::PropertyActionRequest>(&text) {
                Ok(body) => json_of(me_app::sell_property(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "lease-property" => {
            let Some(text) = request else {
                eprintln!("lease-property needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::PropertyActionRequest>(&text) {
                Ok(body) => json_of(me_app::lease_property(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "end-property-lease" => {
            let Some(text) = request else {
                eprintln!("end-property-lease needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::PropertyActionRequest>(&text) {
                Ok(body) => json_of(me_app::end_property_lease(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "claim-district" => {
            let Some(text) = request else {
                eprintln!("claim-district needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::ClaimDistrictRequest>(&text) {
                Ok(body) => json_of(me_app::claim_district(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "district-detail" => {
            let Some(text) = request else {
                eprintln!("district-detail needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::DistrictDetailRequest>(&text) {
                Ok(body) => json_of(me_app::get_district_detail(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "guard-district" => {
            let Some(text) = request else {
                eprintln!("guard-district needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::GuardDistrictRequest>(&text) {
                Ok(body) => json_of(me_app::guard_district(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "press-rival" => {
            let Some(text) = request else {
                eprintln!("press-rival needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::PressRivalRequest>(&text) {
                Ok(body) => json_of(me_app::press_rival(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "hire-guard" => {
            let Some(text) = request else {
                eprintln!("hire-guard needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::HireGuardRequest>(&text) {
                Ok(body) => json_of(me_app::hire_guard(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "dismiss-guard" => {
            let Some(text) = request else {
                eprintln!("dismiss-guard needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::DismissGuardRequest>(&text) {
                Ok(body) => json_of(me_app::dismiss_guard(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "declare-war" => {
            let Some(text) = request else {
                eprintln!("declare-war needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::DeclareWarRequest>(&text) {
                Ok(body) => json_of(me_app::declare_war(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "attack-district" => {
            let Some(text) = request else {
                eprintln!("attack-district needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::AttackDistrictRequest>(&text) {
                Ok(body) => json_of(me_app::attack_district(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "bribe-official" => {
            let Some(text) = request else {
                eprintln!("bribe-official needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::PoliceDistrictRequest>(&text) {
                Ok(body) => json_of(me_app::bribe_official(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "lay-low" | "hire-lawyer" | "jail-lawyer" | "pay-fixer" | "order-crew"
        | "serve-jail-day" => {
            let text = request.unwrap_or_else(|| "{}".to_owned());
            match serde_json::from_str::<me_app::PoliceEmptyRequest>(&text) {
                Ok(body) => {
                    let result = match command.as_str() {
                        "lay-low" => me_app::lay_low(&dir, &body),
                        "hire-lawyer" => me_app::hire_lawyer(&dir, &body),
                        "jail-lawyer" => me_app::jail_lawyer(&dir, &body),
                        "pay-fixer" => me_app::pay_fixer(&dir, &body),
                        "order-crew" => me_app::order_crew(&dir, &body),
                        _ => me_app::serve_jail_day(&dir, &body),
                    };
                    json_of(result)
                }
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "offer-truce" => {
            let Some(text) = request else {
                eprintln!("offer-truce needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::OfferTruceRequest>(&text) {
                Ok(body) => json_of(me_app::offer_truce(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        "demand-tribute" => {
            let Some(text) = request else {
                eprintln!("demand-tribute needs --request with a JSON body");
                return ExitCode::from(2);
            };
            match serde_json::from_str::<me_app::DemandTributeRequest>(&text) {
                Ok(body) => json_of(me_app::demand_tribute(&dir, &body)),
                Err(error) => {
                    eprintln!("The request could not be read: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        other => {
            eprintln!("unknown ipc command: {other}");
            print_usage();
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn json_of<T: serde::Serialize>(
    value: Result<T, me_app::AppError>,
) -> Result<String, me_app::AppError> {
    let value = value?;
    Ok(serde_json::to_string(&value)?)
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("version") => print_version(),
        Some("prove") => run_proof(&mut args),
        Some("run-script") => run_script(&mut args),
        Some("balance") => run_balance(&mut args),
        Some("ipc") => run_ipc(&mut args),
        Some("--help" | "-h" | "help") => {
            print_usage();
            ExitCode::SUCCESS
        }
        _ => {
            print_usage();
            ExitCode::from(2)
        }
    }
}
