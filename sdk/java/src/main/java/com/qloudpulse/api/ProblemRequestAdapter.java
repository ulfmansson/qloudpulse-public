package com.qloudpulse.api;

import com.microsoft.kiota.RequestInformation;
import com.microsoft.kiota.authentication.AuthenticationProvider;
import com.microsoft.kiota.bundle.DefaultRequestAdapter;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParsableFactory;
import com.microsoft.kiota.serialization.ValuedEnumParser;
import com.qloudpulse.api.generated.models.Problem;
import java.util.HashMap;
import java.util.List;
import okhttp3.Call;

/**
 * Kiota's request adapter, but a status the contract does not document for a route is read as a {@link Problem} too,
 * where Kiota would throw a bare ApiException. ProblemBodies gives such a response a problem body when it has none.
 */
final class ProblemRequestAdapter extends DefaultRequestAdapter {
    ProblemRequestAdapter(AuthenticationProvider authenticationProvider, Call.Factory client) {
        super(authenticationProvider, null, null, client);
    }

    private static HashMap<String, ParsableFactory<? extends Parsable>> withProblem(
            HashMap<String, ParsableFactory<? extends Parsable>> errorMappings) {
        HashMap<String, ParsableFactory<? extends Parsable>> mappings =
                errorMappings == null ? new HashMap<>() : new HashMap<>(errorMappings);
        mappings.putIfAbsent("XXX", Problem::createFromDiscriminatorValue);
        return mappings;
    }

    @Override
    public <T extends Parsable> List<T> sendCollection(
            RequestInformation requestInfo,
            HashMap<String, ParsableFactory<? extends Parsable>> errorMappings,
            ParsableFactory<T> factory) {
        return super.sendCollection(requestInfo, withProblem(errorMappings), factory);
    }

    @Override
    public <T extends Parsable> T send(
            RequestInformation requestInfo,
            HashMap<String, ParsableFactory<? extends Parsable>> errorMappings,
            ParsableFactory<T> factory) {
        return super.send(requestInfo, withProblem(errorMappings), factory);
    }

    @Override
    public <T> T sendPrimitive(
            RequestInformation requestInfo,
            HashMap<String, ParsableFactory<? extends Parsable>> errorMappings,
            Class<T> targetClass) {
        return super.sendPrimitive(requestInfo, withProblem(errorMappings), targetClass);
    }

    @Override
    public <T> List<T> sendPrimitiveCollection(
            RequestInformation requestInfo,
            HashMap<String, ParsableFactory<? extends Parsable>> errorMappings,
            Class<T> targetClass) {
        return super.sendPrimitiveCollection(requestInfo, withProblem(errorMappings), targetClass);
    }

    @Override
    public <T extends Enum<T>> T sendEnum(
            RequestInformation requestInfo,
            HashMap<String, ParsableFactory<? extends Parsable>> errorMappings,
            ValuedEnumParser<T> enumParser) {
        return super.sendEnum(requestInfo, withProblem(errorMappings), enumParser);
    }

    @Override
    public <T extends Enum<T>> List<T> sendEnumCollection(
            RequestInformation requestInfo,
            HashMap<String, ParsableFactory<? extends Parsable>> errorMappings,
            ValuedEnumParser<T> enumParser) {
        return super.sendEnumCollection(requestInfo, withProblem(errorMappings), enumParser);
    }
}
