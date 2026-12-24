import Contacts
import PlopData
import PlopScreens

/// 연락처. 말한 이름만 찾고 목록 전체를 읽지 않는다.
enum People {
    static func find(_ wish: Wish) async throws -> Hand.Done {
        guard let name = wish["query"], !name.isEmpty else { throw Hand.Cannot(say("누구를 찾을지 알 수 없어요")) }
        guard (try? await CNContactStore().requestAccess(for: .contacts)) == true else { throw Hand.Cannot.denied(say("연락처")) }
        let people = await look(for: name)
        return .init(people.isEmpty ? say("‘\(name)’ 연락처가 없어요") : say("‘\(name)’ 연락처 \(people.count)개를 plop 에 알려 줬어요"), ["people": .array(people)])
    }

    @concurrent private static func look(for name: String) async -> [JSON] {
        let keys = [CNContactGivenNameKey, CNContactFamilyNameKey, CNContactOrganizationNameKey, CNContactPhoneNumbersKey, CNContactEmailAddressesKey] as [any CNKeyDescriptor]
        let found = (try? CNContactStore().unifiedContacts(matching: CNContact.predicateForContacts(matchingName: name), keysToFetch: keys)) ?? []
        return found.prefix(20).map { person in
            let full = person.familyName + person.givenName
            return [
                "name": .string(full.isEmpty ? person.organizationName : full), "org": .string(person.organizationName),
                "phones": .array(person.phoneNumbers.map { .string($0.value.stringValue) }), "emails": .array(person.emailAddresses.map { .string($0.value as String) }),
            ]
        }
    }
}
