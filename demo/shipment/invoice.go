package shipment

import (
	"context"
	"time"

	"go.temporal.io/api/serviceerror"
	"go.temporal.io/sdk/activity"
	"go.temporal.io/sdk/client"
	"go.temporal.io/sdk/workflow"
)

// Started from an activity, not as a child, so Temporal records no link: gl finds it.
const (
	OpenInvoiceName  = "open_invoice"
	IssueInvoiceName = "issue_invoice"
)

func InvoiceWorkflowType(version string) string { return "invoice-" + version }

type InvoiceInput struct {
	InvoiceID          string `json:"invoice_id"`
	ShipmentWorkflowID string `json:"shipment_workflow_id"`
	AmountUSD          int    `json:"amount_usd"`
}

func OpenInvoice(ctx context.Context, s Shipment) (Result, error) {
	id := "INV-" + s.ID
	_, err := activity.GetClient(ctx).ExecuteWorkflow(ctx, client.StartWorkflowOptions{
		ID:        id,
		TaskQueue: WorkflowType(s.Version),
	}, InvoiceWorkflowType(s.Version), InvoiceInput{
		InvoiceID:          id,
		ShipmentWorkflowID: activity.GetInfo(ctx).WorkflowExecution.ID,
		AmountUSD:          s.ValueUSD / 20,
	})
	if _, started := err.(*serviceerror.WorkflowExecutionAlreadyStarted); err != nil && !started {
		return nil, err
	}
	return Result{"invoice": map[string]any{"id": id, "status": "OPEN"}}, nil
}

func IssueInvoice(ctx context.Context, in InvoiceInput) error {
	return work(ctx, in.InvoiceID, 50, 300)
}

// InvoiceWorkflow bills a shipment; it knows the shipment only by the id in its input.
func InvoiceWorkflow(ctx workflow.Context, in InvoiceInput) (Result, error) {
	ctx = workflow.WithActivityOptions(ctx, workflow.ActivityOptions{
		StartToCloseTimeout: 30 * time.Second,
	})
	if err := workflow.ExecuteActivity(ctx, IssueInvoiceName, in).Get(ctx, nil); err != nil {
		return nil, err
	}
	return Result{"invoice_id": in.InvoiceID, "status": "ISSUED"}, nil
}
