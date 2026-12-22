using System;
using System.Net.Http;
using System.Threading.Tasks;

namespace HttpClientPerUseGood
{
    public sealed class PriceLoader(IClientSource source, HttpMessageHandler shared)
    {
        private static readonly HttpClient Client = new(
            new SocketsHttpHandler { PooledConnectionLifetime = TimeSpan.FromMinutes(5) });

        public static async Task<string> LoadAsync(Uri url)
        {
            using var request = new HttpRequestMessage(HttpMethod.Get, url);
            using HttpResponseMessage response = await Client.SendAsync(request);
            return await response.Content.ReadAsStringAsync();
        }

        public async Task<string> LoadFromFactoryAsync(Uri url)
        {
            using HttpClient client = source.Create("prices");
            return await client.GetStringAsync(url);
        }

        // The handler, and with it the connection pool, is shared.
        public async Task<string> LoadWithSharedHandlerAsync(Uri url)
        {
            using var client = new HttpClient(shared, disposeHandler: false);
            return await client.GetStringAsync(url + "?q=using var client = new HttpClient()");
        }
    }

    public interface IClientSource { HttpClient Create(string name); }
}
