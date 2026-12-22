using System;
using System.Net.Http;
using System.Net.Security;

namespace TlsAcceptAnyGood
{
    public static class Partner
    {
        // One known certificate, by its SHA-256 hash; everything else needs a clean check.
        public static HttpClientHandler Pinned(string expectedHash) => new()
        {
            ServerCertificateCustomValidationCallback = (request, certificate, chain, errors) =>
                errors == SslPolicyErrors.None
                || certificate?.GetCertHashString(System.Security.Cryptography.HashAlgorithmName.SHA256) == expectedHash,
        };

        public static SslClientAuthenticationOptions Strict() => new()
        {
            RemoteCertificateValidationCallback = (_, _, _, errors) => errors == SslPolicyErrors.None,
        };

        // RemoteCertificateValidationCallback = (_, _, _, _) => true would switch the check off.
        public static string Hint => "ServerCertificateCustomValidationCallback = (a, b, c, d) => true";

        public static Func<int, bool> Always { get; } = _ => true;
    }
}
