// Qualification harness only; this is not shipped with the product distribution.
const status = document.getElementById("status");
const receiptElement = document.getElementById("receipt");

try {
  status.textContent = "Running the bounded independent core oracles.";
  const module = await import("./wasm/sov_time_core_oracle.js");
  await module.default();
  const receipt = JSON.parse(module.verify_core_oracles());
  const accepted = receipt.schema === "sov-time-core-oracle/1"
    && receipt.base_policy_cases === 33408
    && receipt.two_task_cases === 9408
    && receipt.three_task_cases === 24000
    && receipt.named_traces === true
    && receipt.resource_boundaries === true
    && receipt.admission_boundaries === true;
  if (!accepted) throw new Error("Incomplete or unexpected qualification receipt");
  window.__SOV_TIME_CORE_ORACLE_RECEIPT__ = receipt;
  receiptElement.textContent = JSON.stringify(receipt, null, 2);
  status.textContent = "Every declared core oracle completed successfully.";
  document.body.dataset.state = "passed";
} catch (error) {
  receiptElement.textContent = String(error);
  status.textContent = "Core qualification failed; inspect the recorded diagnostic.";
  document.body.dataset.state = "failed";
}
