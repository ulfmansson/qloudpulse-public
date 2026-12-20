package qloudpulse

import (
	"testing"

	absser "github.com/microsoft/kiota-abstractions-go/serialization"
	jsonser "github.com/microsoft/kiota-serialization-json-go"

	"github.com/qloudpulse/qloudpulse-public/sdk/go/api/models"
)

// The answers the library has to survive: what /v1 may send under its contract's rules for client authors (null
// fields, members it adds later, new values in an x-extensible-enum field, a refusal type it adds later).

func decode(t *testing.T, body string, ctor absser.ParsableFactory) absser.Parsable {
	t.Helper()
	node, err := jsonser.NewJsonParseNode([]byte(body))
	if err != nil {
		t.Fatalf("parse: %v", err)
	}
	v, err := node.GetObjectValue(ctor)
	if err != nil {
		t.Fatalf("decode: %v", err)
	}
	return v
}

func TestExportWithNullsAnUnknownFieldAndNewEnumValues(t *testing.T) {
	e := decode(t, `{
		"id": "0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30",
		"kind": "parquet",
		"from": "2026-01",
		"to": "2026-10",
		"state": "archived",
		"reason": null,
		"requestedAt": "2026-11-17T09:12:03Z",
		"startedAt": null,
		"finishedAt": null,
		"expiresAt": "2026-11-24T09:12:03Z",
		"fileName": null,
		"sizeBytes": null,
		"file": null,
		"region": "eu-north-1"
	}`, models.CreateExportFromDiscriminatorValue).(models.Exportable)

	if got := deref(e.GetState()); got != "archived" {
		t.Errorf("state = %q, want the new value archived kept as it came", got)
	}
	if got := deref(e.GetKind()); got != "parquet" {
		t.Errorf("kind = %q, want the new value parquet kept as it came", got)
	}
	if e.GetReason() != nil || e.GetStartedAt() != nil || e.GetFinishedAt() != nil || e.GetFileName() != nil ||
		e.GetSizeBytes() != nil || e.GetFile() != nil {
		t.Errorf("null fields read as set")
	}
	if e.GetId() == nil || e.GetId().String() != "0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30" {
		t.Errorf("id = %v", e.GetId())
	}
	if e.GetRequestedAt() == nil || e.GetRequestedAt().UTC().Format("2006-01-02T15:04:05Z") != "2026-11-17T09:12:03Z" {
		t.Errorf("requestedAt = %v", e.GetRequestedAt())
	}
	region, ok := e.GetAdditionalData()["region"]
	if !ok {
		t.Fatalf("the unknown field region is not in GetAdditionalData(): %v", e.GetAdditionalData())
	}
	if s, ok := region.(*string); !ok || *s != "eu-north-1" {
		t.Errorf("additional data region = %#v, want \"eu-north-1\"", region)
	}
}

func TestExportOverTwoGiB(t *testing.T) {
	e := decode(t, `{"id": "0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30", "kind": "focus", "from": "2026-01", "to": "2026-10",
		"state": "ready", "requestedAt": "2026-11-17T09:12:03Z", "expiresAt": "2026-11-24T09:12:03Z", "sizeBytes": 5368709120}`,
		models.CreateExportFromDiscriminatorValue).(models.Exportable)
	// sizeBytes is int64 in the contract: an export over 2 GiB is read whole.
	if got := e.GetSizeBytes(); got == nil || *got != 5368709120 {
		t.Errorf("sizeBytes = %v, want 5368709120", got)
	}
}

func TestAllocationDailyWithBillStatusNullAndNew(t *testing.T) {
	a := decode(t, `{
		"key": "Team",
		"value": "payments",
		"from": "2026-11-01",
		"to": "2026-11-03",
		"currency": "USD",
		"days": [
			{"day": "2026-11-01", "direct": "12.5", "shared": "0.25", "total": "12.75", "billStatus": null},
			{"day": "2026-11-02", "direct": "11", "shared": "0", "total": "11", "billStatus": "corrected"}
		]
	}`, models.CreateAllocationDailyFromDiscriminatorValue).(models.AllocationDailyable)

	days := a.GetDays()
	if len(days) != 2 {
		t.Fatalf("days = %d, want 2", len(days))
	}
	if days[0].GetBillStatus() != nil {
		t.Errorf("billStatus null read as %q", *days[0].GetBillStatus())
	}
	if got := deref(days[1].GetBillStatus()); got != "corrected" {
		t.Errorf("billStatus = %q, want the new value corrected kept as it came", got)
	}
	if got := deref(days[0].GetTotal()); got != "12.75" {
		t.Errorf("total = %q, want the decimal string as sent", got)
	}
	if days[1].GetDay() == nil || days[1].GetDay().String() != "2026-11-02" {
		t.Errorf("day = %v", days[1].GetDay())
	}
}

func TestProblemWithANewType(t *testing.T) {
	p := decode(t, `{
		"type": "https://qloudpulse.com/api-reference.html#problem-something-new",
		"status": 409,
		"title": "Something new",
		"detail": "A refusal this library does not know yet.",
		"instance": "/v1/exports",
		"retryIn": 30
	}`, models.CreateProblemFromDiscriminatorValue).(*models.Problem)

	if got := ProblemType(p); got != "https://qloudpulse.com/api-reference.html#problem-something-new" {
		t.Errorf("type = %q, want the new type kept as it came", got)
	}
	if got := ProblemStatus(p); got != 409 {
		t.Errorf("status = %d, want 409, to handle a type it does not know by", got)
	}
	if deref(p.GetDetail()) == "" {
		t.Errorf("detail lost")
	}
	if _, ok := p.GetAdditionalData()["retryIn"]; !ok {
		t.Errorf("the unknown member retryIn is not in GetAdditionalData()")
	}
}

func deref(s *string) string {
	if s == nil {
		return ""
	}
	return *s
}
