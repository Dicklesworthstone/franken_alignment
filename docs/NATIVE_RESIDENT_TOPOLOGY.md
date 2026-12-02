# Native resident publication with retained topology

`supervise_publication serve-native-generated` accepts a topology profile alongside a finite native Message and Finish sequence. Each release checks the selected source before numerical work, and the driver's existing publication gate checks it again after human approval. The sequence keeps one source allowance and one Stop listener across its handoffs. Each successful Message still needs a confirmed execution before the next entry starts.

```sh
supervise_publication serve-native-generated CONFIG SEQUENCE REVIEWER \
  --topology-profile CREATE_TOPOLOGY --retain-history-anchor history-1.bin

supervise_publication serve-native-generated CONFIG SUFFIX REVIEWER \
  --after-message 92 --topology-profile RECOVER_TOPOLOGY \
  --history-anchor history-1.bin --retain-history-anchor history-2.bin
```

Use the same [native topology profile formats](NATIVE_GENERATED_TOPOLOGY.md) as the single-request service. Creation requires a `fa.mediated-create/2` profile specifying a new source-checkpoint destination. For recovery the `fa.mediated-submit/2` profile names the matching source checkpoint, original topology, successor source and a new checkpoint destination. An interrupted unsubmitted generation uses `--continue-generation` with the same pair of input archives and both new outputs. Recovery validates the exact history cut and retained source expenditure before the next source can bind.

The service preflights all scheduled endpoints and recipe/asset paths against archive destinations. A source failure after the recovery Fence retains the acknowledged history and source checkpoint for a corrected invocation. Terminal Stop takes the same sealed recovery path. Healthy completion or refusal retains the pair after the last action. Uncertain storage cannot export a stale checkpoint.

### Independent evaluation and Andon accounting

Select the evaluator when creating the original store. The following invocation
opens a single authenticated evaluator endpoint for the entire resident sequence.

```sh
supervise_publication serve-native-generated CONFIG SEQUENCE REVIEWER \
  --topology-profile CREATE_TOPOLOGY --retain-history-anchor history-1.bin \
  --andon ANDON_PROFILE --evaluator-profile EVALUATOR
```

For a remaining suffix, supply the original protocol and accounting windows,
the current evaluation recovery floors and a new independently authenticated
evaluator session. For a pending numerical generation, use
`--continue-generation` in place of `--after-message 92`.

```sh
supervise_publication serve-native-generated CONFIG SUFFIX REVIEWER \
  --after-message 92 --topology-profile RECOVER_TOPOLOGY \
  --history-anchor history-1.bin --retain-history-anchor history-2.bin \
  --andon ANDON_PROFILE --evaluator-profile NEW_EVALUATOR \
  --evaluation-recovery EVALUATION_REQUIREMENTS
```

The sealed recovery cursor verifies the selected accounting requirements and
the source checkpoint against the same history before the recovery Fence. At
that boundary, authenticated Stop can retain the terminal archive pair. A live
successor continues with its spent source allowance, original numerical
progress and retained evaluator cases. The new evaluator can assess an earlier
undecided case while a later Message or Finish still requires human approval.

Both publication modes support the ordinary stream and simple witness files.
Governor, numerical operator, precheck and credential-activation selections
remain outside this composition.

The service regressions exercise three real actor/reviewer exchanges, loss of the topology source during the second review, retained-prefix Finish recovery, missing next source, a future socket collision, the evaluated prefix and Finish, continued pending generation and authenticated Stop during evaluated recovery. They use fixture weights and helper programs. Required remote execution remains pending.
