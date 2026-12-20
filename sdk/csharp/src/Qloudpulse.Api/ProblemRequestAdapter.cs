using System;
using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;
using Microsoft.Kiota.Abstractions;
using Microsoft.Kiota.Abstractions.Serialization;
using Microsoft.Kiota.Abstractions.Store;
using Qloudpulse.Api.Generated.Models;

namespace Qloudpulse.Api
{
    /// <summary>
    /// Kiota's request adapter, but a status the contract does not document for a route is read as a
    /// <see cref="Problem"/> too, where Kiota would throw a bare <see cref="ApiException"/>. ProblemBodyHandler gives
    /// such a response a problem body when it has none. A refusal Kiota still cannot read as one (a JSON body that is
    /// not an object, say) is turned into an <c>about:blank</c> Problem here.
    /// </summary>
    internal sealed class ProblemRequestAdapter : IRequestAdapter
    {
        private readonly IRequestAdapter _inner;

        internal ProblemRequestAdapter(IRequestAdapter inner)
        {
            _inner = inner;
        }

        public ISerializationWriterFactory SerializationWriterFactory => _inner.SerializationWriterFactory;

        public string? BaseUrl
        {
            get => _inner.BaseUrl;
            set => _inner.BaseUrl = value;
        }

        public void EnableBackingStore(IBackingStoreFactory backingStoreFactory) => _inner.EnableBackingStore(backingStoreFactory);

        public Task<T?> ConvertToNativeRequestAsync<T>(RequestInformation request, CancellationToken cancellationToken = default) =>
            _inner.ConvertToNativeRequestAsync<T>(request, cancellationToken);

        public Task<ModelType?> SendAsync<ModelType>(RequestInformation requestInfo, ParsableFactory<ModelType> factory,
            Dictionary<string, ParsableFactory<IParsable>>? errorMapping = null, CancellationToken cancellationToken = default)
            where ModelType : IParsable =>
            Refusals(() => _inner.SendAsync(requestInfo, factory, WithProblem(errorMapping), cancellationToken));

        public Task<IEnumerable<ModelType>?> SendCollectionAsync<ModelType>(RequestInformation requestInfo, ParsableFactory<ModelType> factory,
            Dictionary<string, ParsableFactory<IParsable>>? errorMapping = null, CancellationToken cancellationToken = default)
            where ModelType : IParsable =>
            Refusals(() => _inner.SendCollectionAsync(requestInfo, factory, WithProblem(errorMapping), cancellationToken));

        public Task<ModelType?> SendPrimitiveAsync<ModelType>(RequestInformation requestInfo,
            Dictionary<string, ParsableFactory<IParsable>>? errorMapping = null, CancellationToken cancellationToken = default) =>
            Refusals(() => _inner.SendPrimitiveAsync<ModelType>(requestInfo, WithProblem(errorMapping), cancellationToken));

        public Task<IEnumerable<ModelType>?> SendPrimitiveCollectionAsync<ModelType>(RequestInformation requestInfo,
            Dictionary<string, ParsableFactory<IParsable>>? errorMapping = null, CancellationToken cancellationToken = default) =>
            Refusals(() => _inner.SendPrimitiveCollectionAsync<ModelType>(requestInfo, WithProblem(errorMapping), cancellationToken));

        public Task SendNoContentAsync(RequestInformation requestInfo,
            Dictionary<string, ParsableFactory<IParsable>>? errorMapping = null, CancellationToken cancellationToken = default) =>
            Refusals(async () =>
            {
                await _inner.SendNoContentAsync(requestInfo, WithProblem(errorMapping), cancellationToken).ConfigureAwait(false);
                return true;
            });

        private static Dictionary<string, ParsableFactory<IParsable>> WithProblem(Dictionary<string, ParsableFactory<IParsable>>? errorMapping)
        {
            var mapping = errorMapping == null
                ? new Dictionary<string, ParsableFactory<IParsable>>(StringComparer.OrdinalIgnoreCase)
                : new Dictionary<string, ParsableFactory<IParsable>>(errorMapping, StringComparer.OrdinalIgnoreCase);
            if (!mapping.ContainsKey("XXX"))
            {
                mapping["XXX"] = Problem.CreateFromDiscriminatorValue;
            }
            return mapping;
        }

        private static async Task<T> Refusals<T>(Func<Task<T>> send)
        {
            try
            {
                return await send().ConfigureAwait(false);
            }
            catch (ApiException e) when (e.ResponseStatusCode >= 400 && !IsGenerated(e))
            {
                throw new Problem
                {
                    Type = "about:blank",
                    Status = e.ResponseStatusCode,
                    Title = "HTTP " + e.ResponseStatusCode,
                    Detail = e.Message,
                    ResponseStatusCode = e.ResponseStatusCode,
                    ResponseHeaders = e.ResponseHeaders,
                };
            }
        }

        // A refusal the contract gives a type of its own (Problem, or POST /v1/events' Ingested400Error) is thrown as
        // it is: a plain ApiException is Kiota's, when it could not read the body.
        private static bool IsGenerated(ApiException e) => e.GetType() != typeof(ApiException);
    }
}
