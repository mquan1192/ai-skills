import java.io.InputStream;
import java.io.Reader;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.stream.XMLInputFactory;
import javax.xml.stream.XMLStreamReader;
import org.w3c.dom.Document;

class InvoiceXml {
    static final String NO_DTD = "http://apache.org/xml/features/disallow-doctype-decl";

    // DocumentBuilderFactory.newInstance() alone reads external entities.
    static Document read(InputStream in) throws Exception {
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        factory.setFeature(NO_DTD, true);
        return factory.newDocumentBuilder().parse(in);
    }

    static XMLStreamReader stream(Reader in) throws Exception {
        XMLInputFactory factory = XMLInputFactory.newFactory();
        factory.setProperty(XMLInputFactory.SUPPORT_DTD, false);
        return factory.createXMLStreamReader(in);
    }

    static Document hardened(InputStream in) throws Exception {
        return harden(DocumentBuilderFactory.newInstance()).newDocumentBuilder().parse(in);
    }

    private static DocumentBuilderFactory harden(DocumentBuilderFactory factory) throws Exception {
        factory.setFeature(NO_DTD, true);
        return factory;
    }

    static Document empty() throws Exception {
        return DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
    }

    static java.time.LocalDate day(String text) {
        return java.time.LocalDate.parse(text);
    }
}
