//! A generated inventory with a matching replay report and complete proof.
use super::*;
use crate::{
    collect::{checksum, payload},
    files::hash,
    readiness::evaluate,
};

pub fn hashed(value: impl Into<Json>) -> String {
    hash(value.into().text())
}

/// Seal a saved row again, so only the change itself can be rejected.
pub fn sealed(row: &Json) -> Json {
    let mut row = payload(row);
    let key = hash(row.text());
    let checksum = checksum(&key, &row);
    row.set("evidenceKey", key);
    row.set("checksum", checksum);
    row.set("reused", false);
    row
}

pub struct Example {
    pub plan: Json,
    pub report: Json,
    pub proof: Json,
    pub initial: Json,
}

impl Example {
    pub fn new(apps: usize, screens: usize) -> Result<Self> {
        let binary = hashed("binary");
        let (mut planned, mut projects, mut rows) = (Vec::new(), Vec::new(), Vec::new());
        for i in 0..apps {
            let app = format!("app{i}");
            let id = |n: f64| hashed(vec![Json::from(app.as_str()), n.into()]);
            let project = obj! {
                "app" => app.as_str(),
                "revision" => &hashed(app.as_str())[..40],
                "build" => id(1.0),
                "modelHash" => id(2.0),
            };
            let (mut targets, mut inventory) = (Vec::new(), Vec::new());
            for n in 0..screens {
                let (route, screen) = (format!("/{n}"), format!("screen{n}"));
                let locale = if n % 2 == 1 { "ko" } else { "en" };
                targets.push(obj! {
                    "id" => screen.as_str(),
                    "route" => route.as_str(),
                    "locale" => locale,
                    "probes" => vec!["title"],
                    "dynamic" => vec!["scroll", "lazyLoad", "stateChange"],
                });
                inventory.push(obj! {
                    "screen" => screen.as_str(), "route" => route.as_str(), "component" => screen.as_str(),
                });
                for (width, height) in [(390.0, 844.0), (768.0, 1024.0), (1440.0, 920.0)] {
                    let mut row = data(
                        r#"{"state":"combined","execution":"executed","content":"observed","expectations":["heading"],
                            "expectationMatch":"matched","stateMatch":"matched","mockedResources":false,"unknownSheetCount":0,
                            "timeEvidence":{"settleMs":500,"capped":false,"beyondHorizon":false,"maxStates":8,"horizonMs":10000},
                            "truncatedStates":false,"offeredTimes":[500],"localeMatch":"matched","blockers":[]}"#,
                    )?;
                    row.extend(obj! {
                        "app" => app.as_str(), "build" => &project["build"], "route" => route.as_str(),
                        "screen" => screen.as_str(), "component" => screen.as_str(), "locale" => locale,
                        "width" => width, "height" => height,
                    });
                    rows.push(sealed(&row));
                }
            }
            let mut plan = project.clone();
            plan.set("repository", format!("org/{app}"));
            plan.set("screens", targets);
            planned.push(plan);
            let mut actual = project;
            actual.set("inputEvidenceVersion", 1.0);
            actual.set("inputsHash", Json::Null);
            actual.set("inputAssetsHash", Json::Null);
            actual.set("inventory", inventory);
            projects.push(actual);
        }
        let plan =
            obj! { "version" => 1.0, "binaryHash" => binary.as_str(), "projects" => planned };
        let report = obj! {
            "version" => 1.0, "binaryHash" => binary, "projects" => projects, "rows" => rows,
        };
        let initial = evaluate(&plan, std::slice::from_ref(&report), None)?;
        let observed = data(
            r#"{"rendered":true,"ssim":0.95,"localeMatched":true,"criticalMissing":0,"falseVerified":0,
                "probes":["title"],"geometryErrorsPx":[4],
                "dynamic":{"scroll":true,"lazyLoad":true,"stateChange":true}}"#,
        )?;
        let cases: Vec<Json> = initial["cases"]
            .items()
            .iter()
            .map(|case| {
                let mut proof = observed.clone();
                proof.set("evidenceKey", &case["evidenceKey"]);
                proof
            })
            .collect();
        let mut benchmark = data(
            r#"{"machine":"test","platform":"test","firstMapMs":[3000],"hundredScreensMs":[30000],"switchMs":[100],
                "missedUpdates":0,"panZoomFps":60,"normalPeakBytes":1e9,"largePeakBytes":3e9,
                "largeProjectScreens":1000,"elementsOnScreen":10000,"runs":1000,"crashes":0,"sourceWrites":0,
                "unauthorizedRequests":0,"sensitiveDataLeaks":0,"defaultBrowserLaunches":0}"#,
        )?;
        let mut reloads = vec![500.0; 19];
        reloads.push(700.0);
        benchmark.set("reloadMs", reloads);
        let proof = obj! {
            "version" => 1.0, "campaign" => &initial["campaign"], "cases" => cases, "benchmark" => benchmark,
        };
        Ok(Self {
            plan,
            report,
            proof,
            initial,
        })
    }

    /// Score the replay report alone.
    pub fn replayed(&self) -> Result<Json> {
        evaluate(&self.plan, std::slice::from_ref(&self.report), None)
    }

    pub fn scored(&self) -> Result<Json> {
        self.with_proof(&self.proof)
    }

    pub fn with_proof(&self, proof: &Json) -> Result<Json> {
        evaluate(&self.plan, std::slice::from_ref(&self.report), Some(proof))
    }

    /// Bind the proof to the inventory as it is now.
    pub fn rebind(&mut self) -> Result {
        self.proof.set("campaign", &self.replayed()?["campaign"]);
        Ok(())
    }

    /// Change the first row and seal it again.
    pub fn reseal(&mut self, patch: &str) -> Result {
        let row = with(&self.report["rows"][0], patch)?;
        put(&mut self.report, "rows.0", sealed(&row));
        Ok(())
    }

    /// Change every row without sealing it again.
    pub fn each_row(&mut self, change: impl Fn(&mut Json) -> Result) -> Result {
        let mut rows = self.report["rows"].items().to_vec();
        rows.iter_mut().try_for_each(change)?;
        self.report.set("rows", rows);
        Ok(())
    }

    pub fn each_case(&mut self, change: impl Fn(usize, &mut Json)) {
        let mut cases = self.proof["cases"].items().to_vec();
        for (index, case) in cases.iter_mut().enumerate() {
            change(index, case);
        }
        self.proof.set("cases", cases);
    }
}

pub fn drop_last(target: &mut Json, path: &str) {
    let list = path.split('.').fold(&*target, |value, key| {
        key.parse::<usize>()
            .map_or_else(|_| &value[key], |index| &value[index])
    });
    let mut items = list.items().to_vec();
    items.pop();
    put(target, path, items);
}
