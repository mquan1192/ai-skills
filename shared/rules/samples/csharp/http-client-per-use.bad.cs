using System;
using System.Net.Http;
using System.Threading.Tasks;

namespace HttpClientPerUseBad
{
    public static class PriceLoader
    {
        public static async Task<string> LoadAsync(Uri url)
        {
            using var client = new HttpClient(); // flagged
            return await client.GetStringAsync(url);
        }

        public static async Task<string> LoadWithTimeoutAsync(Uri url)
        {
            using (HttpClient client = new() { Timeout = TimeSpan.FromSeconds(5) }) // flagged
            {
                return await client.GetStringAsync(url);
            }
        }

        public static async Task<string> LoadWithBaseAsync(Uri baseUrl, string item)
        {
            using (var client = new HttpClient { BaseAddress = baseUrl }) // flagged
                return await client.GetStringAsync(item);
        }
    }
}
