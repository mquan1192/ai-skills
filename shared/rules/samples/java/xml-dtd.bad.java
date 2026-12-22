import java.io.InputStream;
import java.io.Reader;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.parsers.SAXParserFactory;
import javax.xml.stream.XMLInputFactory;
import javax.xml.stream.XMLStreamReader;
import org.w3c.dom.Document;
import org.xml.sax.helpers.DefaultHandler;

class InvoiceXml {
    static Document read(InputStream in) throws Exception {
        return DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in); // flagged
    }

    static void scan(InputStream in, DefaultHandler handler) throws Exception {
        SAXParserFactory factory = SAXParserFactory.newInstance(); // flagged
        factory.setNamespaceAware(true);
        factory.newSAXParser().parse(in, handler);
    }

    static XMLStreamReader stream(Reader in) throws Exception {
        XMLInputFactory factory = XMLInputFactory.newFactory(); // flagged
        return factory.createXMLStreamReader(in);
    }

    static Document hardened(InputStream in) throws Exception {
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        return factory.newDocumentBuilder().parse(in);
    }
}
