Checked with .NET SDK 10.0.116 (C# 14) and the analyzers of that SDK on Linux, 2026-12-22.

# C#: ten faults with Bad / Good pairs

A code such as `CS-ASYNC-02` names a rule of the pack: `q code rules csharp --code CS-ASYNC-02` prints it. "Found by" names the analyzer that reports the fault; `read` means that only a reader finds it. None of the analyzers named here is on by default: every Bad block builds without a warning. The blocks need `ImplicitUsings` and .NET 6. A project rule wins over this file.

## Contents

1 lost `async` lambda · 2 swallowed stop · 3 `using` ends too early · 4 `HttpClient` per call · 5 culture in data · 6 culture in comparison · 7 rounding of money · 8 `DateTime` kinds · 9 legacy code page · 10 enum from outside

## Pairs

### 1. `CS-ASYNC-02`: an `async` lambda passed as an `Action` becomes `async void`

```csharp
// Bad: returns before a mail is sent; an exception in send ends the process
public static class InvoiceMails
{
    public static void SendAll(IEnumerable<string> numbers, Func<string, Task> send) =>
        Parallel.ForEach(numbers, async number => await send(number));
}
```

```csharp
// Good
public static class InvoiceMails
{
    public static Task SendAll(IEnumerable<string> numbers, Func<string, Task> send) =>
        Parallel.ForEachAsync(numbers, async (number, ct) => await send(number));
}
```

`List.ForEach` has the same fault; `Task.Factory.StartNew(async …)` returns the outer task only. Found by: read, or `q code lang-scan`.

### 2. `CS-ASYNC-04`: a broad `catch` also swallows a stop by the caller

```csharp
// Bad: a cancelled call answers "cached", and the caller goes on
public static class RateLoader
{
    public static async Task<string> LoadAsync(Func<CancellationToken, Task<string>> call, CancellationToken ct)
    {
        try { return await call(ct); }
        catch (Exception) { return "cached"; }
    }
}
```

```csharp
// Good: a time-out still gives "cached", a stop by the caller goes up
public static class RateLoader
{
    public static async Task<string> LoadAsync(Func<CancellationToken, Task<string>> call, CancellationToken ct)
    {
        try { return await call(ct); }
        catch (Exception) when (!ct.IsCancellationRequested) { return "cached"; }
    }
}
```

`catch (OperationCanceledException) { throw; }` is not enough: a time-out of `HttpClient` throws that type too. Found by: read.

### 3. `CS-CORE-01`: `using` closes the object while the returned task still needs it

```csharp
// Bad: ObjectDisposedException, or an empty file when the task is not awaited
public static class TicketFile
{
    public static Task ExportAsync(string path, Func<TextWriter, Task> write)
    {
        using var writer = new StreamWriter(path);
        return write(writer);
    }
}
```

```csharp
// Good
public static class TicketFile
{
    public static async Task ExportAsync(string path, Func<TextWriter, Task> write)
    {
        await using var writer = new StreamWriter(path);
        await write(writer);
    }
}
```

A lazy sequence has the same fault: call `ToList()` first. Found by: `CA2025`, for some forms only.

### 4. `CS-CORE-02`: a new `HttpClient` for each call opens a new connection for each call

```csharp
// Bad: the client is disposed, but under load the ports run out (documentation)
public static class PriceClient
{
    public static async Task<string> GetAsync(Uri url)
    {
        using var client = new HttpClient();
        return await client.GetStringAsync(url);
    }
}
```

```csharp
// Good: one client; the lifetime makes it look up DNS again
public static class PriceClient
{
    private static readonly HttpClient Client = new(
        new SocketsHttpHandler { PooledConnectionLifetime = TimeSpan.FromMinutes(5) });

    public static Task<string> GetAsync(Uri url) => Client.GetStringAsync(url);
}
```

Use the project's `IHttpClientFactory` when it has one. Found by: read, or `q code lang-scan`.

### 5. `CS-CORE-03`: numbers and dates in a file follow the culture of the machine

```csharp
// Bad: with vi-VN, "1.500" is read as 1500 and 1.5 is written as "1,5"
public static class CsvPrice
{
    public static decimal Read(string field) => decimal.Parse(field);
    public static string Write(DateTime day, decimal price) => $"{day:yyyy-MM-dd}|{price}";
}
```

```csharp
// Good
using System.Globalization;

public static class CsvPrice
{
    public static decimal Read(string field) => decimal.Parse(field, CultureInfo.InvariantCulture);
    public static string Write(DateTime day, decimal price) =>
        string.Create(CultureInfo.InvariantCulture, $"{day:yyyy-MM-dd}|{price}");
}
```

With th-TH the year becomes 2569. Found by: `CA1305` for `Parse` and `ToString`; it is silent on `$"…"`.

### 6. `CS-CORE-04`: `StartsWith(text)` compares by language, not by character

```csharp
// Bad: "/ad\u00ADmin" (a hidden hyphen) starts with "/admin"; in tr-TR "file" is not "FILE"
public static class AccessPath
{
    public static bool IsAdmin(string path) => path.StartsWith("/admin");
    public static bool SameCode(string a, string b) => a.ToUpper() == b.ToUpper();
}
```

```csharp
// Good
public static class AccessPath
{
    public static bool IsAdmin(string path) => path.StartsWith("/admin", StringComparison.Ordinal);
    public static bool SameCode(string a, string b) => a.Equals(b, StringComparison.OrdinalIgnoreCase);
}
```

`IndexOf(string)`, `EndsWith` and `Compare` have the fault too; `==`, `Equals` and `Contains` are ordinal. Found by: `CA1310`, `CA1311`.

### 7. `CS-CORE-06`: `Math.Round` rounds a half to the even number

```csharp
// Bad: 2.5 becomes 2, and 3.5 becomes 4
public static class Tax
{
    public static decimal On(decimal price, decimal rate) => Math.Round(price * rate);
}
```

```csharp
// Good: the business rule is named (here: a half goes away from zero)
public static class Tax
{
    public static decimal On(decimal price, decimal rate) =>
        Math.Round(price * rate, 0, MidpointRounding.AwayFromZero);
}
```

Ask which rounding the business uses. Found by: read.

### 8. `CS-CORE-09`: `DateTime` comparison ignores `Kind`

```csharp
// Bad: Parse turns the "Z" text into local time; in Tokyo a token lives nine hours too long
public static class Token
{
    public static bool IsExpired(string until, DateTimeOffset now) => DateTime.Parse(until) <= now.UtcDateTime;
}
```

```csharp
// Good
using System.Globalization;

public static class Token
{
    public static bool IsExpired(string until, DateTimeOffset now) =>
        DateTimeOffset.Parse(until, CultureInfo.InvariantCulture, DateTimeStyles.AssumeUniversal) <= now;
}
```

A server in UTC does not show the fault. Found by: read (`CA1305` only asks for a culture).

### 9. `CS-CORE-10`: a legacy code page writes `?` for a character it lacks

```csharp
// Bad: the name "Nguyễn" is stored as "Nguy?n", without an error
using System.Text;

public static class LegacyExport
{
    public static byte[] ToShiftJis(string text)
    {
        Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
        return Encoding.GetEncoding(932).GetBytes(text);
    }
}
```

```csharp
// Good: EncoderFallbackException names the character
using System.Text;

public static class LegacyExport
{
    public static byte[] ToShiftJis(string text)
    {
        Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
        return Encoding.GetEncoding(932, EncoderFallback.ExceptionFallback, DecoderFallback.ExceptionFallback)
            .GetBytes(text);
    }
}
```

Found by: read.

### 10. `CS-CORE-12`: `Enum.TryParse` and a cast accept numbers that no member has

```csharp
// Bad: "99" returns true
public enum OrderState { Open = 1, Closed = 2 }

public static class OrderInput
{
    public static bool TryRead(string text, out OrderState state) => Enum.TryParse(text, out state);
}
```

```csharp
// Good
public enum OrderState { Open = 1, Closed = 2 }

public static class OrderInput
{
    public static bool TryRead(string text, out OrderState state) =>
        Enum.TryParse(text, out state) && Enum.IsDefined(state);
}
```

A `[Flags]` enum needs a mask: `IsDefined` refuses a combination. Found by: read.
