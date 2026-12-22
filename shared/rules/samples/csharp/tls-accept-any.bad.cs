using System.Net.Http;
using System.Net.Security;

namespace TlsAcceptAnyBad
{
    public static class Partner
    {
        public static HttpClientHandler First() => new()
        {
            ServerCertificateCustomValidationCallback = (request, certificate, chain, errors) => true, // flagged
        };

        public static HttpClientHandler Second()
        {
            var handler = new HttpClientHandler();
            handler.ServerCertificateCustomValidationCallback = // flagged
                HttpClientHandler.DangerousAcceptAnyServerCertificateValidator;
            handler.ServerCertificateCustomValidationCallback = delegate { return true; }; // flagged
            return handler;
        }

        public static SslClientAuthenticationOptions Third()
        {
            var options = new SslClientAuthenticationOptions();
            options.RemoteCertificateValidationCallback += (_, _, _, _) => { return true; }; // flagged
            return options;
        }
    }
}
