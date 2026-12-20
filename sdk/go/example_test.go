package qloudpulse_test

import (
	"context"
	"fmt"
	"log"
	"os"
	"time"

	abs "github.com/microsoft/kiota-abstractions-go"
	"github.com/microsoft/kiota-abstractions-go/serialization"

	qloudpulse "github.com/qloudpulse/qloudpulse-public/sdk/go"
	"github.com/qloudpulse/qloudpulse-public/sdk/go/api/models"
	v1 "github.com/qloudpulse/qloudpulse-public/sdk/go/api/v1"
)

// An API key (qpk_) reads: here, the last seven days of cost, one row per day.
func ExampleNew_apiKey() {
	client, err := qloudpulse.New(os.Getenv("QLOUDPULSE_API_KEY"))
	if err != nil {
		log.Fatal(err)
	}
	to := time.Now().UTC()
	from := serialization.NewDateOnly(to.AddDate(0, 0, -7))
	costs, err := client.V1().Costs().Get(context.Background(), &abs.RequestConfiguration[v1.CostsRequestBuilderGetQueryParameters]{
		QueryParameters: &v1.CostsRequestBuilderGetQueryParameters{From: from, To: serialization.NewDateOnly(to)},
	})
	if err != nil {
		log.Fatal(err)
	}
	for _, row := range costs.GetRows() {
		fmt.Println(*row.GetPeriod(), *row.GetEffectiveCost(), *row.GetBillingCurrency())
	}
}

// A source token (qpev_) writes: here, a release marker from a pipeline.
func ExampleNew_sourceToken() {
	client, err := qloudpulse.New(os.Getenv("QLOUDPULSE_SOURCE_TOKEN"))
	if err != nil {
		log.Fatal(err)
	}
	event := models.NewEvent()
	title, service, environment, version := "checkout v2.31.0", "checkout", "prod", "v2.31.0"
	kind := models.RELEASE_EVENT_TYPE
	event.SetTitle(&title)
	event.SetTypeEscaped(&kind)
	event.SetService(&service)
	event.SetEnvironment(&environment)
	event.SetVersion(&version)
	body := v1.NewEventsPostRequestBody()
	body.SetEvent(event)
	if _, err := client.V1().Events().Post(context.Background(), body, nil); err != nil {
		log.Fatal(err)
	}
}

// Every refusal is a *models.Problem: tell them apart by type, and handle a type you do not know by its status.
func ExampleAsProblem() {
	client, err := qloudpulse.New(os.Getenv("QLOUDPULSE_API_KEY"))
	if err != nil {
		log.Fatal(err)
	}
	_, err = client.V1().Exports().Get(context.Background(), nil)
	if p, ok := qloudpulse.AsProblem(err); ok {
		switch {
		case qloudpulse.ProblemType(p) == qloudpulse.ProblemNotAnAPIKey:
			log.Fatal("make a new API key under Settings, API keys")
		case qloudpulse.ProblemStatus(p) >= 500:
			log.Fatal("qloudpulse is having trouble; try again later")
		default:
			log.Fatal(*p.GetDetail())
		}
	}
}
