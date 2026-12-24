package qloudpulse

import (
	"errors"

	"github.com/qloudpulse/qloudpulse-public/sdk/go/api/models"
)

// AsProblem gives the refusal in err, if it is one. Every refusal the client returns is a *models.Problem, whatever
// its status, except a 400 from POST /v1/events: the contract gives that one its own type, *v1.EventsIngested400Error,
// with each refused event in it, and errors.As finds it by that type.
//
// Tell refusals apart by their type, one of the Problem* constants, and handle a type you do not know by its status:
//
//	if p, ok := qloudpulse.AsProblem(err); ok && qloudpulse.ProblemType(p) == qloudpulse.ProblemExportNotReady {
//		// poll again
//	}
func AsProblem(err error) (*models.Problem, bool) {
	var p *models.Problem
	if errors.As(err, &p) {
		return p, true
	}
	return nil, false
}

// ProblemType gives a problem's type URI, "" if it has none.
func ProblemType(p *models.Problem) string {
	if p == nil || p.GetTypeEscaped() == nil {
		return ""
	}
	return *p.GetTypeEscaped()
}

// ProblemStatus gives a problem's HTTP status: the one in its body, or the response's when the body has none.
func ProblemStatus(p *models.Problem) int {
	if p == nil {
		return 0
	}
	if s := p.GetStatus(); s != nil {
		return int(*s)
	}
	return p.ResponseStatusCode
}
