# Infrastructure checklist

Read the section that the task touches. Numbers restart in each section and are not rule pack codes: do not cite them as codes in a review. "Run" in the last column means that the row was also shown with a tool on 2026-12-22: Terraform 1.17.3 (local state, built-in provider), `kubectl` and API server 1.38.0 without nodes, so nothing that needs a running pod.

## Terraform

| No. | Rule | How to check | Source |
|---|---|---|---|
| 1 | S3 state: `use_lockfile = true`. DynamoDB locking is deprecated | the `backend "s3"` block | TF |
| 2 | `sensitive = true` hides a value in the normal output only. State and saved plan keep it in clear text, and `show` or `state show` print a value that the provider derived from it. Prefer ephemeral values or write-only arguments where the provider has them | look for passwords in `variable`, `output` and resource arguments | TF, run |
| 3 | Rename or move a resource with a `moved` block. Without it the plan destroys the old one and creates a new one | the plan says "has moved to" and 0 to destroy | run |
| 4 | `prevent_destroy` stops a replace, but not a deletion of the whole block: the guard goes away with it. For data, turn on the deletion protection of the resource itself as well | the plan after the edit; the provider's protection argument | run |
| 5 | Stop managing a resource without deleting it: a `removed` block with `destroy = false` | the plan says "will no longer be managed" and 0 to destroy | run |
| 6 | `terraform test` applies and then destroys, unless the `run` block has `command = plan` | read every `*.tftest.hcl` first | TF, run |
| 7 | `validate` needs providers and modules in place. `init -backend=false` gets them without the state, and it is a download | `.terraform/` exists | TF, run |
| 8 | `terraform version` asks a HashiCorp server for the newest release. `CHECKPOINT_DISABLE=1` stops that | the environment of the command | run |

## Kubernetes

| No. | Rule | How to check | Source |
|---|---|---|---|
| 1 | A readiness probe on whatever takes traffic. Slow start: a startup probe, not a long initial delay. Liveness only for what a restart cures, never a check of a dependency: a wrong one can bring down one replica after the other | what the probe endpoint calls | K8S |
| 2 | Set requests and a memory limit. Over the memory limit the container is killed; a CPU limit only slows it: decide the CPU limit from measured use | `resources` of every container | K8S |
| 3 | Aim at the Restricted profile: `runAsNonRoot: true`, `allowPrivilegeEscalation: false`, drop `ALL`, `seccompProfile.type: RuntimeDefault` | `kubectl diff` against a namespace that has the label `pod-security.kubernetes.io/enforce=restricted`: a bare Pod is refused (exit above 1), a Deployment only gets a warning line. Setting the label is a change | K8S, run |
| 4 | `automountServiceAccountToken: false` when the pod does not call the API | pod spec or service account | K8S |
| 5 | A Secret object is not encrypted at rest by default, and its values are only base64 | cluster encryption settings; who may read secrets | K8S, run |
| 6 | A secret as a plain `env` value shows in `describe`, `get -o yaml` and `diff`. `kubectl diff` masks only Secret objects, and `describe secret` prints a service account token | look for literal values under `env` | run |
| 7 | Before a drain: a disruption budget for each service that must stay up, and more than one replica. A drain evicts pods, so it is a change | `kubectl get pdb` | K8S |
| 8 | Rollback: write down the previous image digest or revision. `rollout undo` restores the pod template only, not a ConfigMap or the data | `kubectl rollout history` | K8S; last part general practice |
| 9 | `kubectl diff` does not refuse an unknown field: it warns and still ends with 0 or 1. `apply` refuses it | read the warning lines of the diff | run |

## Images

| No. | Rule | How to check | Source |
|---|---|---|---|
| 1 | Tag plus digest for a production base image. A tag can be moved to other content | `FROM name:tag@sha256:…` | DOCK |
| 2 | A build secret comes through `RUN --mount=type=secret`, never `ARG` or `ENV`: both stay in the image | look for tokens in `ARG`, `ENV`, copied files | DOCK |
| 3 | Build tools stay in an earlier stage; the last stage runs as a non-root user | last `FROM` and `USER` | DOCK |
| 4 | `docker build` pulls base images and runs every `RUN` line on this machine: ask first | the `FROM` and `RUN` lines | general practice |

## CI

| No. | Rule | How to check | Source |
|---|---|---|---|
| 1 | `permissions:` at the top, read only, raised for a single job | every workflow file | GH |
| 2 | Cloud access with OIDC and short-lived tokens, not a stored long-lived key; limit the trust to repository and branch | cloud login step; the trust policy | GH |
| 3 | Text from an event (`github.event…`: title, branch name, body) never stands inside `run:`. Pass it through `env:` and quote the variable | search for `${{ github.event` and `github.head_ref` in `run:` | GH |
| 4 | `pull_request_target`, `workflow_run` and `issue_comment` run with secrets. Never run the fork's code there, also not through its build script or an artifact it produced | what such a workflow checks out or downloads, and the step after it | GH |
| 5 | A third-party action by full commit SHA; a tag can be moved | `uses:` lines | GH |

## Monitoring

| No. | Rule | How to check | Source |
|---|---|---|---|
| 1 | No user id, request id or raw path as a metric attribute: every combination costs memory. Use the route template | attributes of new metrics | OTEL |
| 2 | Alert on what users feel (errors, latency), with a link to a runbook. Do not invent a target number | alert rules | general practice |
| 3 | No personal data and no token in logs | new log lines | general practice |

## Sources

All read on 2026-12-22. The rules are in our own words.

| Key | Source | Licence | Read at |
|---|---|---|---|
| TF | [Terraform documentation](https://github.com/hashicorp/web-unified-docs), folder `v1.17.x` | BUSL-1.1 | `4172115` |
| K8S | [Kubernetes documentation](https://github.com/kubernetes/website) | CC BY 4.0 | `2ae1bcc` |
| DOCK | [Docker documentation](https://github.com/docker/docs) | Apache-2.0 | `4649f6e` |
| GH | [GitHub Actions documentation](https://github.com/github/docs) | CC BY 4.0 | `c314987` |
| OTEL | [OpenTelemetry documentation](https://github.com/open-telemetry/opentelemetry.io) | CC BY 4.0 | `4258fd6` |
