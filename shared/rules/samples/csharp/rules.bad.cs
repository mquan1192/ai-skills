using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Data.Common;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Net.Http;
using System.Net.Security;
using System.Text;
using System.Text.Json;
using System.Threading;
using System.Threading.Tasks;

namespace RulesBad
{
    // CS-ASYNC-01
    public sealed class StockScreen
    {
        public int Load(IStockApi api) => api.CountAsync("A-1").Result;

        public async Task<int> LoadTwoAsync(IStockApi api)
        {
            Task<int> second = api.CountAsync("B-2");
            int first = await api.CountAsync("A-1");
            return first + second.Result;
        }
    }

    // CS-ASYNC-02
    public static class InvoiceMails
    {
        public static void SendAll(IEnumerable<string> numbers, Func<string, Task> send) =>
            Parallel.ForEach(numbers, async number => await send(number));

        public static Task StartNightly(Func<Task> job) =>
            Task.Factory.StartNew(async () => await job(), TaskCreationOptions.LongRunning);

        public static async void SendOne(string number, Func<string, Task> send) => await send(number);
    }

    // CS-ASYNC-03
    public static class ExportStep
    {
        public static async Task CopyAsync(Stream from, Stream to, CancellationToken ct)
        {
            await from.CopyToAsync(to);
            await to.FlushAsync();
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
            catch (Exception)
            {
                return "cached";
            }
        }
    }

    // CS-ASYNC-05
    public sealed class Gate
    {
        private readonly TaskCompletionSource _opened = new();

        public Task Opened => _opened.Task;

        public void Open() => _opened.TrySetResult();
    }

    // CS-ASYNC-06
    public sealed class StockCounter
    {
        private readonly ConcurrentDictionary<string, int> _counts = new();

        public void Add(string item) =>
            _counts[item] = _counts.TryGetValue(item, out int n) ? n + 1 : 1;

        public int Read(string item) => _counts[item];
    }

    // CS-CORE-01
    public static class TicketFile
    {
        public static Task ExportAsync(string path, string text)
        {
            using var writer = new StreamWriter(path);
            return WriteAllAsync(writer, text);
        }

        public static IEnumerable<string> ReadOpen(string path)
        {
            using var reader = new StreamReader(path);
            return OpenLines(reader);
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
        public static async Task<string> GetAsync(Uri url)
        {
            using var client = new HttpClient();
            return await client.GetStringAsync(url);
        }
    }

    // CS-CORE-03
    public static class CsvPrice
    {
        public static decimal Read(string field) => decimal.Parse(field);

        public static string Write(DateTime day, decimal price) =>
            day.ToString("yyyy-MM-dd") + "|" + $"{price}";
    }

    // CS-CORE-04
    public static class AccessPath
    {
        public static bool IsAdmin(string path) => path.StartsWith("/admin");

        public static bool SameCode(string a, string b) => a.ToUpper() == b.ToUpper();
    }

    // CS-CORE-05
    public static class OrderTotals
    {
        public static long Cents(int quantity, int unitCents) => quantity * unitCents;

        public static decimal DoneRate(int done, int all) => done / all;
    }

    // CS-CORE-06
    public static class TaxAmount
    {
        public static decimal OnPrice(decimal price, decimal rate) => Math.Round(price * rate);
    }

    // CS-CORE-07
    public static class Instalments
    {
        public static IEnumerable<DateOnly> Due(DateOnly first, int count)
        {
            DateOnly due = first;
            for (int i = 0; i < count; i++)
            {
                yield return due;
                due = due.AddMonths(1);
            }
        }
    }

    // CS-CORE-08
    public static class BusinessDay
    {
        public static DateOnly Of(DateTimeOffset instant) => DateOnly.FromDateTime(instant.UtcDateTime);
    }

    // CS-CORE-09
    public static class TokenExpiry
    {
        public static bool IsExpired(string expiresAt, DateTime utcNow) =>
            DateTime.Parse(expiresAt, CultureInfo.InvariantCulture) <= utcNow;
    }

    // CS-CORE-10
    public static class LegacyExport
    {
        public static byte[] ToShiftJis(string text)
        {
            Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
            return Encoding.GetEncoding(932).GetBytes(text);
        }
    }

    // CS-CORE-11
    public static class ShortTitle
    {
        public static string Cut(string title, int max) =>
            title.Length <= max ? title : title.Substring(0, max);

        public static bool FitsColumn(string title, int maxBytes) => title.Length <= maxBytes;
    }

    // CS-CORE-12
    public static class OrderInput
    {
        public static OrderState FromCode(int code) => (OrderState)code;

        public static bool TryRead(string text, out OrderState state) => Enum.TryParse(text, out state);
    }

    // CS-SEC-01
    public static class CustomerQuery
    {
        public static DbCommand ByName(DbConnection connection, string name)
        {
            DbCommand command = connection.CreateCommand();
            command.CommandText = $"SELECT id FROM customer WHERE name = '{name}'";
            return command;
        }
    }

    // CS-SEC-02
    public static class Attachments
    {
        public static string PathFor(string folder, string name) => Path.Combine(folder, name);

        public static void Unpack(ZipArchive archive, string folder)
        {
            foreach (ZipArchiveEntry entry in archive.Entries)
                entry.ExtractToFile(Path.Combine(folder, entry.FullName));
        }
    }

    // CS-SEC-03
    public static class MessageReader
    {
        public static object? Read(string typeName, string json) =>
            JsonSerializer.Deserialize(json, Type.GetType(typeName)!);

        public static Newtonsoft.Json.JsonSerializerSettings Settings() =>
            new() { TypeNameHandling = Newtonsoft.Json.TypeNameHandling.All };
    }

    // CS-SEC-04
    public static class FileTool
    {
        public static ProcessStartInfo Print(string tool, string name) =>
            new(tool) { Arguments = $"--title {name}", RedirectStandardOutput = true };
    }

    // CS-SEC-05
    public static class ToolRunner
    {
        public static string Run(ProcessStartInfo info)
        {
            using Process process = Process.Start(info)!;
            process.WaitForExit();
            return process.StandardOutput.ReadToEnd() + process.StandardError.ReadToEnd();
        }
    }

    // CS-SEC-06
    public static class PartnerClient
    {
        public static HttpClientHandler Handler() => new()
        {
            ServerCertificateCustomValidationCallback = (request, certificate, chain, errors) => true,
        };

        public static SslClientAuthenticationOptions Options() => new()
        {
            RemoteCertificateValidationCallback = (sender, certificate, chain, errors) => true,
        };
    }

    public enum OrderState { Open = 1, Closed = 2 }

    public interface IStockApi { Task<int> CountAsync(string item); }
}

// Small local stand-in for the library, so that this file builds alone.
namespace Newtonsoft.Json
{
    public enum TypeNameHandling { None = 0, All = 3 }

    public class JsonSerializerSettings { public TypeNameHandling TypeNameHandling { get; set; } }
}
