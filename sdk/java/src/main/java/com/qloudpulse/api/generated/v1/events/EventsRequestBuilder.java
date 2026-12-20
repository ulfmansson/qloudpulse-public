package com.qloudpulse.api.generated.v1.events;

import com.microsoft.kiota.BaseRequestBuilder;
import com.microsoft.kiota.BaseRequestConfiguration;
import com.microsoft.kiota.HttpMethod;
import com.microsoft.kiota.RequestAdapter;
import com.microsoft.kiota.RequestInformation;
import com.microsoft.kiota.RequestOption;
import com.microsoft.kiota.serialization.ComposedTypeWrapper;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParsableFactory;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import com.qloudpulse.api.generated.models.Event;
import com.qloudpulse.api.generated.models.Ingested;
import com.qloudpulse.api.generated.models.Problem;
import java.util.Collection;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * Builds and executes requests for operations under /v1/events
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class EventsRequestBuilder extends BaseRequestBuilder {
    /**
     * Instantiates a new {@link EventsRequestBuilder} and sets the default values.
     * @param pathParameters Path parameters for the request
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public EventsRequestBuilder(@jakarta.annotation.Nonnull final HashMap<String, Object> pathParameters, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/events", pathParameters);
    }
    /**
     * Instantiates a new {@link EventsRequestBuilder} and sets the default values.
     * @param rawUrl The raw URL to use for the request builder.
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public EventsRequestBuilder(@jakarta.annotation.Nonnull final String rawUrl, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/events", rawUrl);
    }
    /**
     * Marks one change on your cost charts, or up to 100 sent together as `{&quot;events&quot;: [...]}`. A batch is taken whole or not at all: when one event is refused, nothing is taken and the 400 says which and why, so a retry after fixing it adds nothing twice. An event with the same `id` as one already taken replaces it (docs/adr/0117). The body is read up to 1 MB, and a source may send 600 events a minute.
     * @param body The request body
     * @return a {@link Ingested}
     * @throws Ingested400Error When receiving a 400 status code
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 413 status code
     * @throws Problem When receiving a 429 status code
     */
    @jakarta.annotation.Nullable
    public Ingested post(@jakarta.annotation.Nonnull final EventsPostRequestBody body) {
        return post(body, null);
    }
    /**
     * Marks one change on your cost charts, or up to 100 sent together as `{&quot;events&quot;: [...]}`. A batch is taken whole or not at all: when one event is refused, nothing is taken and the 400 says which and why, so a retry after fixing it adds nothing twice. An event with the same `id` as one already taken replaces it (docs/adr/0117). The body is read up to 1 MB, and a source may send 600 events a minute.
     * @param body The request body
     * @param requestConfiguration Configuration for the request such as headers, query parameters, and middleware options.
     * @return a {@link Ingested}
     * @throws Ingested400Error When receiving a 400 status code
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 413 status code
     * @throws Problem When receiving a 429 status code
     */
    @jakarta.annotation.Nullable
    public Ingested post(@jakarta.annotation.Nonnull final EventsPostRequestBody body, @jakarta.annotation.Nullable final java.util.function.Consumer<PostRequestConfiguration> requestConfiguration) {
        Objects.requireNonNull(body);
        final RequestInformation requestInfo = toPostRequestInformation(body, requestConfiguration);
        final HashMap<String, ParsableFactory<? extends Parsable>> errorMapping = new HashMap<String, ParsableFactory<? extends Parsable>>();
        errorMapping.put("400", Ingested400Error::createFromDiscriminatorValue);
        errorMapping.put("401", Problem::createFromDiscriminatorValue);
        errorMapping.put("413", Problem::createFromDiscriminatorValue);
        errorMapping.put("429", Problem::createFromDiscriminatorValue);
        return this.requestAdapter.send(requestInfo, errorMapping, Ingested::createFromDiscriminatorValue);
    }
    /**
     * Marks one change on your cost charts, or up to 100 sent together as `{&quot;events&quot;: [...]}`. A batch is taken whole or not at all: when one event is refused, nothing is taken and the 400 says which and why, so a retry after fixing it adds nothing twice. An event with the same `id` as one already taken replaces it (docs/adr/0117). The body is read up to 1 MB, and a source may send 600 events a minute.
     * @param body The request body
     * @return a {@link RequestInformation}
     */
    @jakarta.annotation.Nonnull
    public RequestInformation toPostRequestInformation(@jakarta.annotation.Nonnull final EventsPostRequestBody body) {
        return toPostRequestInformation(body, null);
    }
    /**
     * Marks one change on your cost charts, or up to 100 sent together as `{&quot;events&quot;: [...]}`. A batch is taken whole or not at all: when one event is refused, nothing is taken and the 400 says which and why, so a retry after fixing it adds nothing twice. An event with the same `id` as one already taken replaces it (docs/adr/0117). The body is read up to 1 MB, and a source may send 600 events a minute.
     * @param body The request body
     * @param requestConfiguration Configuration for the request such as headers, query parameters, and middleware options.
     * @return a {@link RequestInformation}
     */
    @jakarta.annotation.Nonnull
    public RequestInformation toPostRequestInformation(@jakarta.annotation.Nonnull final EventsPostRequestBody body, @jakarta.annotation.Nullable final java.util.function.Consumer<PostRequestConfiguration> requestConfiguration) {
        Objects.requireNonNull(body);
        final RequestInformation requestInfo = new RequestInformation(HttpMethod.POST, urlTemplate, pathParameters);
        requestInfo.configure(requestConfiguration, PostRequestConfiguration::new);
        requestInfo.headers.tryAdd("Accept", "application/json");
        requestInfo.setContentFromParsable(requestAdapter, "application/json", body);
        return requestInfo;
    }
    /**
     * Returns a request builder with the provided arbitrary URL. Using this method means any other path or query parameters are ignored.
     * @param rawUrl The raw URL to use for the request builder.
     * @return a {@link EventsRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public EventsRequestBuilder withUrl(@jakarta.annotation.Nonnull final String rawUrl) {
        Objects.requireNonNull(rawUrl);
        return new EventsRequestBuilder(rawUrl, requestAdapter);
    }
    /**
     * Composed type wrapper for classes {@link EventsPostRequestBodyMember1}, {@link Event}
     */
    @jakarta.annotation.Generated("com.microsoft.kiota")
    public static class EventsPostRequestBody implements ComposedTypeWrapper, Parsable {
        /**
         * Composed type representation for type {@link Event}
         */
        private Event event;
        /**
         * Composed type representation for type {@link EventsPostRequestBodyMember1}
         */
        private EventsPostRequestBodyMember1 eventsPostRequestBodyMember1;
        /**
         * Creates a new instance of the appropriate class based on discriminator value
         * @param parseNode The parse node to use to read the discriminator value and create the object
         * @return a {@link EventsPostRequestBody}
         */
        @jakarta.annotation.Nonnull
        public static EventsPostRequestBody createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
            Objects.requireNonNull(parseNode);
            final EventsPostRequestBody result = new EventsPostRequestBody();
            final ParseNode mappingValueNode = parseNode.getChildNode("");
            if (mappingValueNode != null) {
                final String mappingValue = mappingValueNode.getStringValue();
            }
            return result;
        }
        /**
         * Gets the Event property value. Composed type representation for type {@link Event}
         * @return a {@link Event}
         */
        @jakarta.annotation.Nullable
        public Event getEvent() {
            return this.event;
        }
        /**
         * Gets the eventsPostRequestBodyMember1 property value. Composed type representation for type {@link EventsPostRequestBodyMember1}
         * @return a {@link EventsPostRequestBodyMember1}
         */
        @jakarta.annotation.Nullable
        public EventsPostRequestBodyMember1 getEventsPostRequestBodyMember1() {
            return this.eventsPostRequestBodyMember1;
        }
        /**
         * The deserialization information for the current model
         * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
         */
        @jakarta.annotation.Nonnull
        public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
            if (this.getEvent() != null) {
                return this.getEvent().getFieldDeserializers();
            } else if (this.getEventsPostRequestBodyMember1() != null) {
                return this.getEventsPostRequestBodyMember1().getFieldDeserializers();
            }
            return new HashMap<String, java.util.function.Consumer<ParseNode>>();
        }
        /**
         * Serializes information the current object
         * @param writer Serialization writer to use to serialize this model
         */
        public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
            Objects.requireNonNull(writer);
            if (this.getEvent() != null) {
                writer.writeObjectValue(null, this.getEvent());
            } else if (this.getEventsPostRequestBodyMember1() != null) {
                writer.writeObjectValue(null, this.getEventsPostRequestBodyMember1());
            }
        }
        /**
         * Sets the Event property value. Composed type representation for type {@link Event}
         * @param value Value to set for the Event property.
         */
        public void setEvent(@jakarta.annotation.Nullable final Event value) {
            this.event = value;
        }
        /**
         * Sets the eventsPostRequestBodyMember1 property value. Composed type representation for type {@link EventsPostRequestBodyMember1}
         * @param value Value to set for the eventsPostRequestBodyMember1 property.
         */
        public void setEventsPostRequestBodyMember1(@jakarta.annotation.Nullable final EventsPostRequestBodyMember1 value) {
            this.eventsPostRequestBodyMember1 = value;
        }
    }
    /**
     * Configuration for the request such as headers, query parameters, and middleware options.
     */
    @jakarta.annotation.Generated("com.microsoft.kiota")
    public class PostRequestConfiguration extends BaseRequestConfiguration {
    }
}
