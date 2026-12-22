using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Data.Common;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Net.Http;
using System.Text;
using System.Text.Json;
using System.Threading;
using System.Threading.Tasks;

namespace RulesGood
{
    // CS-ASYNC-01
    public sealed class StockScreen
    {
        public async Task<int> LoadAsync(IStockApi api) => await api.CountAsync("A-1");

        public async Task<int> LoadTwoAsync(IStockApi api)
        {
            Task<int> second = api.CountAsync("B-2");
            int first = await api.CountAsync("A-1");
            return first + await second;
        }
    }

    // CS-ASYNC-02
    public static class InvoiceMails
    {
        public static Task SendAllAsync(IEnumerable<string> numbers, Func<string, Task> send) =>
            Parallel.ForEachAsync(numbers, async (number, ct) => await send(number));

        public static Task StartNightly(Func<Task> job) => Task.Run(async () => await job());

        public static async Task SendOneAsync(string number, Func<string, Task> send) => await send(number);
    }

    // CS-ASYNC-03
    public static class ExportStep
    {
        public static async Task CopyAsync(Stream from, Stream to, CancellationToken ct)
        {
            await from.CopyToAsync(to, ct);
            await to.FlushAsync(ct);
        }
    }

    // CS-ASYNC-04
    public static class RateLoader
    {
        public static async Task<string> LoadAsync(Func<CancellationToken, Task<string>> call, CancellationToken ct)
        {
            try
            {
                return await call(ct);
            }
            catch (Exception) when (!ct.IsCancellationRequested)
            {
                return "cached"; // a time-out of the call lands here, a stop by the caller does not
            }
        }
    }

    // CS-ASYNC-05
    public sealed class Gate
    {
        private readonly TaskCompletionSource _opened = new(TaskCreationOptions.RunContinuationsAsynchronously);

        public Task Opened => _opened.Task;

        public void Open() => _opened.TrySetResult();
    }

    // CS-ASYNC-06
    public sealed class StockCounter
    {
        private readonly ConcurrentDictionary<string, int> _counts = new();

        public void Add(string item) => _counts.AddOrUpdate(item, 1, (_, n) => n + 1);

        public int Read(string item) => _counts[item];
    }

    // CS-CORE-01
    public static class TicketFile
    {
        public static async Task ExportAsync(string path, string text)
        {
            using var writer = new StreamWriter(path);
            await WriteAllAsync(writer, text);
        }

        public static IReadOnlyList<string> ReadOpen(string path)
        {
            using var reader = new StreamReader(path);
            return OpenLines(reader).ToList();
        }

        private static async Task WriteAllAsync(StreamWriter writer, string text)
        {
            await Task.Yield();
            await writer.WriteAsync(text);
        }

        private static IEnumerable<string> OpenLines(StreamReader reader)
        {
            while (reader.ReadLine() is { } line)
                if (line.StartsWith("OPEN", StringComparison.Ordinal)) yield return line;
        }
    }

    // CS-CORE-02
    public static class PriceClient
    {
        private static readonly HttpClient Client = new(
            new SocketsHttpHandler { PooledConnectionLifetime = TimeSpan.FromMinutes(5) });

        public static async Task<string> GetAsync(Uri url) => await Client.GetStringAsync(url);
    }

    // CS-CORE-03
    public static class CsvPrice
    {
        public static decimal Read(string field) => decimal.Parse(field, CultureInfo.InvariantCulture);

        public static string Write(DateTime day, decimal price) =>
            string.Create(CultureInfo.InvariantCulture, $"{day:yyyy-MM-dd}|{price}");
    }

    // CS-CORE-04
    public static class AccessPath
    {
        public static bool IsAdmin(string path) => path.StartsWith("/admin", StringComparison.Ordinal);

        public static bool SameCode(string a, string b) => a.Equals(b, StringComparison.OrdinalIgnoreCase);
    }

    // CS-CORE-05
    public static class OrderTotals
    {
        public static long Cents(int quantity, int unitCents) => (long)quantity * unitCents;

        public static decimal DoneRate(int done, int all) => (decimal)done / all;
    }

    // CS-CORE-06
    public static class TaxAmount
    {
        // The price list says: half a unit goes up.
        public static decimal OnPrice(decimal price, decimal rate) =>
            Math.Round(price * rate, 0, MidpointRounding.AwayFromZero);
    }

    // CS-CORE-07
    public static class Instalments
    {
        public static IEnumerable<DateOnly> Due(DateOnly first, int count)
        {
            for (int i = 0; i < count; i++) yield return first.AddMonths(i);
        }
    }

    // CS-CORE-08
    public static class BusinessDay
    {
        private static readonly TimeZoneInfo Zone = TimeZoneInfo.FindSystemTimeZoneById("Asia/Tokyo");

        public static DateOnly Of(DateTimeOffset instant) =>
            DateOnly.FromDateTime(TimeZoneInfo.ConvertTime(instant, Zone).DateTime);
    }

    // CS-CORE-09
    public static class TokenExpiry
    {
        public static bool IsExpired(string expiresAt, DateTimeOffset now) =>
            DateTimeOffset.Parse(expiresAt, CultureInfo.InvariantCulture, DateTimeStyles.AssumeUniversal) <= now;
    }

    // CS-CORE-10
    public static class LegacyExport
    {
        public static byte[] ToShiftJis(string text)
        {
            Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
            var strict = Encoding.GetEncoding(
                932, EncoderFallback.ExceptionFallback, DecoderFallback.ExceptionFallback);
            return strict.GetBytes(text);
        }
    }

    // CS-CORE-11
    public static class ShortTitle
    {
        public static string Cut(string title, int max)
        {
            var info = new StringInfo(title);
            return info.LengthInTextElements <= max ? title : info.SubstringByTextElements(0, max);
        }

        public static bool FitsColumn(string title, int maxBytes) =>
            Encoding.UTF8.GetByteCount(title) <= maxBytes;
    }

    // CS-CORE-12
    public static class OrderInput
    {
        public static OrderState FromCode(int code) =>
            Enum.IsDefined((OrderState)code) ? (OrderState)code : throw new FormatException("order state");

        public static bool TryRead(string text, out OrderState state) =>
            Enum.TryParse(text, out state) && Enum.IsDefined(state);
    }

    // CS-SEC-01
    public static class CustomerQuery
    {
        public static DbCommand ByName(DbConnection connection, string name)
        {
            DbCommand command = connection.CreateCommand();
            command.CommandText = "SELECT id FROM customer WHERE name = @name";
            DbParameter parameter = command.CreateParameter();
            parameter.ParameterName = "@name";
            parameter.Value = name;
            command.Parameters.Add(parameter);
            return command;
        }
    }

    // CS-SEC-02
    public static class Attachments
    {
        public static string PathFor(string folder, string name)
        {
            string root = Path.GetFullPath(folder + Path.DirectorySeparatorChar);
            string full = Path.GetFullPath(Path.Combine(root, name));
            return full.StartsWith(root, StringComparison.Ordinal) ? full : throw new IOException("outside the folder");
        }

        public static void Unpack(ZipArchive archive, string folder)
        {
            foreach (ZipArchiveEntry entry in archive.Entries)
            {
                if (entry.Name.Length == 0) continue; // a folder
                string target = PathFor(folder, entry.FullName);
                Directory.CreateDirectory(Path.GetDirectoryName(target)!);
                entry.ExtractToFile(target);
            }
        }
    }

    // CS-SEC-03
    public static class MessageReader
    {
        public static object? Read(string kind, string json) => kind switch
        {
            "order" => JsonSerializer.Deserialize<OrderMessage>(json),
            _ => throw new FormatException("message kind"),
        };

        public static Newtonsoft.Json.JsonSerializerSettings Settings() =>
            new() { TypeNameHandling = Newtonsoft.Json.TypeNameHandling.None };
    }

    // CS-SEC-04
    public static class FileTool
    {
        public static ProcessStartInfo Print(string tool, string name) =>
            new(tool) { ArgumentList = { "--title", name }, RedirectStandardOutput = true };
    }

    // CS-SEC-05
    public static class ToolRunner
    {
        public static async Task<string> RunAsync(ProcessStartInfo info)
        {
            using Process process = Process.Start(info)!;
            Task<string> output = process.StandardOutput.ReadToEndAsync();
            Task<string> error = process.StandardError.ReadToEndAsync();
            await process.WaitForExitAsync();
            return await output + await error;
        }
    }

    // CS-SEC-06
    public static class PartnerClient
    {
        // The partner's own root certificate; the normal checks stay on.
        public static SocketsHttpHandler Handler(System.Security.Cryptography.X509Certificates.X509Certificate2 root)
        {
            var policy = new System.Security.Cryptography.X509Certificates.X509ChainPolicy
            {
                TrustMode = System.Security.Cryptography.X509Certificates.X509ChainTrustMode.CustomRootTrust,
            };
            policy.CustomTrustStore.Add(root);
            return new() { SslOptions = { CertificateChainPolicy = policy } };
        }
    }

    public enum OrderState { Open = 1, Closed = 2 }

    public sealed record OrderMessage(int Id);

    public interface IStockApi { Task<int> CountAsync(string item); }
}

// Small local stand-in for the library, so that this file builds alone.
namespace Newtonsoft.Json
{
    public enum TypeNameHandling { None = 0, All = 3 }

    public class JsonSerializerSettings { public TypeNameHandling TypeNameHandling { get; set; } }
}
