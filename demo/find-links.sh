#!/usr/bin/env bash
# The sample's link resolver for `gl`: a shipment's open_invoice result names the invoice
# workflow it started, and an invoice's input names the shipment that started it.
set -euo pipefail

jq -r '.workflow.id as $self
  | [.payloads | .. | objects | (.invoice.id?, .shipment_workflow_id?) // empty | strings]
  | unique | map(select(. != $self)) | .[]'
